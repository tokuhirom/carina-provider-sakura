//! `sakura.secret_manager.Vault`.
//!
//! Lifecycle:
//!
//! - **Identifier**: the server-assigned resource ID (`vault_id`).
//! - **Create**: `POST /secretmanager/vaults` with the KMS key that
//!   encrypts the vault's secrets.
//! - **Update**: `PUT` changes name, description and tags. The KMS key
//!   cannot change (`VaultRequest` has no `KmsKeyID`), so `kms_key_id` is
//!   create-only.
//! - **Delete**: `DELETE`; an already deleted vault counts as deleted.
//!   Deleting a vault deletes its secrets, so the schema prevents destroy
//!   by default.
//! - **Uncertain create**: names are not unique, so the provider adopts a
//!   vault only when exactly one vault matches name, KMS key, description
//!   and tags.

use crate::SakuraProvider;
use crate::attrs::{
    Attrs, check_patch_keys, invalid, non_empty, observed_tags, persisted, request,
};
use crate::errors::provider_error;
use crate::schema::SECRET_MANAGER_VAULT;
use crate::secretmanager::types::{Vault, WrappedCreateVaultRequest, WrappedVaultRequest};
use crate::transport::Transport;
use carina_plugin_sdk::protocol::types::Observation;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::json;
use std::collections::BTreeMap;

const UPDATABLE: [&str; 3] = ["name", "description", "tags"];

/// Upper bound on list pages walked while recovering an uncertain create.
const MAX_RECOVERY_PAGES: i64 = 20;
const PAGE_SIZE: i64 = 100;

#[derive(Debug, PartialEq)]
struct Desired {
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    kms_key_id: String,
}

fn desired(attrs: &Attrs) -> Result<Desired, ProviderError> {
    Ok(Desired {
        name: attrs.required_string("name")?,
        description: attrs.string("description")?.filter(|d| !d.is_empty()),
        tags: attrs.string_list("tags")?.unwrap_or_default(),
        kms_key_id: attrs.required_string("kms_key_id")?,
    })
}

fn vault_request(desired: &Desired) -> serde_json::Value {
    json!({
        "Name": desired.name,
        // An empty description clears it; omitting it would keep it.
        "Description": desired.description.clone().unwrap_or_default(),
        "Tags": desired.tags,
    })
}

/// Observed attributes of a vault.
pub(crate) fn attributes(vault: &Vault) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::from([
        ("name".into(), Value::String(vault.name.to_string())),
        ("vault_id".into(), Value::String(vault.id.clone())),
        ("kms_key_id".into(), Value::String(vault.kms_key_id.clone())),
        (
            "created_at".into(),
            Value::String(vault.created_at.0.clone()),
        ),
    ]);
    if let Some(description) = non_empty(&vault.description) {
        map.insert("description".into(), description);
    }
    if let Some(tags) = observed_tags(vault.tags.as_ref()) {
        map.insert("tags".into(), tags);
    }
    map
}

fn matches(vault: &Vault, desired: &Desired) -> bool {
    *vault.name == desired.name
        && vault.kms_key_id == desired.kms_key_id
        && non_empty(&vault.description) == desired.description.clone().map(Value::String)
        && vault
            .tags
            .as_ref()
            .map(|tags| tags.iter().map(|tag| (**tag).clone()).collect::<Vec<_>>())
            .unwrap_or_default()
            == desired.tags
}

fn find_created<T: Transport>(provider: &SakuraProvider<T>, desired: &Desired) -> Option<Vault> {
    let client = provider.secretmanager();
    let mut found = Vec::new();
    for page in 0..MAX_RECOVERY_PAGES {
        let list = client
            .list_vaults(Some(&PAGE_SIZE), Some(&(page * PAGE_SIZE)))
            .ok()?;
        let done = list.vaults.len() < PAGE_SIZE as usize;
        found.extend(
            list.vaults
                .into_iter()
                .filter(|vault| matches(vault, desired)),
        );
        if done {
            break;
        }
    }
    match found.len() {
        1 => found.pop(),
        _ => None,
    }
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    match provider
        .secretmanager()
        .read_vault(&identifier.as_str().to_string())
    {
        Ok(response) => Ok(ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: attributes(&response.vault),
            },
        }),
        Err(error) if error.is_not_found() => Ok(ReadOutcome::NotFound { id: id.clone() }),
        Err(error) => Err(provider_error(SECRET_MANAGER_VAULT, &error)),
    }
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let built = Attrs::desired(&request_.resource.attributes)
        .and_then(|attrs| desired(&attrs))
        .and_then(|desired| {
            let mut vault = vault_request(&desired);
            vault["KmsKeyID"] = json!(desired.kms_key_id);
            let body: WrappedCreateVaultRequest =
                request(SECRET_MANAGER_VAULT, json!({ "Vault": vault }))?;
            Ok((desired, body))
        });
    let (desired, body) = match built {
        Ok(built) => built,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let vault_id = match provider.secretmanager().create_vault(&body) {
        Ok(response) => response.vault.id,
        Err(error) if !error.outcome_unknown() => {
            return Err(attempt.not_created(provider_error(SECRET_MANAGER_VAULT, &error)));
        }
        Err(error) => match find_created(provider, &desired) {
            Some(vault) => Some(vault.id),
            None => {
                return Err(attempt.not_created(
                    ProviderError::api_error(format!(
                        "the create request may have reached SAKURA Cloud ({error}); check \
                         for a Secret Manager vault named {:?} before retrying",
                        desired.name
                    ))
                    .for_provider(crate::PROVIDER_NAME)
                    .with_operation(format!("{SECRET_MANAGER_VAULT}.createVault")),
                ));
            }
        },
    };
    // `CreateVault.ID` is optional in the spec. Without it the vault may
    // exist but cannot be tracked; say what to look for.
    let Some(identifier) = vault_id.and_then(|id| AppliedIdentifier::new(id).ok()) else {
        return Err(attempt.not_created(
            ProviderError::api_error(format!(
                "SAKURA Cloud created a vault named {:?} but returned no ID; import it by ID",
                desired.name
            ))
            .for_provider(crate::PROVIDER_NAME)
            .with_operation(format!("{SECRET_MANAGER_VAULT}.createVault")),
        ));
    };
    // The create response lacks timestamps in the spec (`CreateVault` has
    // them optional), so report a fresh read.
    let issued = attempt.issued(identifier, Sent::AllRequestAttributes);
    match read(provider, id, issued.identifier()) {
        Ok(ReadOutcome::Found { state }) => Ok(issued.succeeded(state.attributes)),
        outcome => {
            let error = invalid("the vault was created but could not be read back");
            let observation = match outcome {
                Ok(outcome) => Observation::Read(outcome),
                Err(error) => Observation::ReadFailed(error),
            };
            Err(issued.identifier_reported(observation, error))
        }
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request_: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    check_patch_keys(SECRET_MANAGER_VAULT, &request_, &UPDATABLE)?;
    let state = request_.state_after_patch();
    let desired = desired(&Attrs::persisted(&state.attributes)?)?;
    let body: WrappedVaultRequest = request(
        SECRET_MANAGER_VAULT,
        json!({ "Vault": vault_request(&desired) }),
    )?;
    let response = provider
        .secretmanager()
        .update_vault(&identifier.as_str().to_string(), &body)
        .map_err(|error| provider_error(SECRET_MANAGER_VAULT, &error))?;
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: persisted(attributes(&response.vault)),
            },
        },
    ))
}

pub(crate) fn delete<T: Transport>(
    provider: &SakuraProvider<T>,
    _id: &ResourceId,
    identifier: &AppliedIdentifier,
    _request: DeleteRequest,
) -> Result<DeleteOutcome<Never>, ProviderError> {
    match provider
        .secretmanager()
        .delete_vault(&identifier.as_str().to_string())
    {
        Ok(()) => Ok(DeleteOutcome::Deleted),
        Err(error) if error.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(error) => Err(provider_error(SECRET_MANAGER_VAULT, &error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kms_key_id_is_required() {
        let attributes = BTreeMap::from([("name".into(), Value::String("app".into()))]);
        assert!(desired(&Attrs::desired(&attributes).unwrap()).is_err());
    }

    #[test]
    fn update_request_has_no_kms_key() {
        let desired = Desired {
            name: "app".into(),
            description: None,
            tags: vec!["web".into()],
            kms_key_id: "110000000000".into(),
        };
        let body = vault_request(&desired);
        assert!(body.get("KmsKeyID").is_none());
        assert_eq!(body["Description"], "");
        let _: WrappedVaultRequest =
            request(SECRET_MANAGER_VAULT, json!({ "Vault": body })).unwrap();
    }
}
