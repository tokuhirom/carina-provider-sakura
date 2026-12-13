//! `sakura.secret_manager.Secret`.
//!
//! Lifecycle:
//!
//! - **Identifier**: `<vault_id>/<name>`. The API addresses a secret by its
//!   vault and name; there is no secret ID.
//! - **Create**: `POST .../secrets` stores the first version. The same
//!   request on an existing name silently adds a version, so create first
//!   lists the vault and refuses a name that is already there (import it
//!   instead) rather than overwrite someone's secret.
//! - **Update**: only `value` changes in place, by storing a new version.
//!   `value` is write-only: the API never returns it, Carina compares it
//!   against what it sent last, and the new value arrives in the patch
//!   (`from` holds secrets only as hashes).
//! - **Delete**: `DELETE .../secrets` with the name removes every version.
//!   A missing secret counts as deleted.
//! - **Uncertain create**: the identifier is known in advance, so it is
//!   reported with a fresh read and Carina tracks the secret.
//! - Not managed: reading values (`unveil`) and older versions.

use crate::SakuraProvider;
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::openapi_runtime::ApiError;
use crate::schema::SECRET_MANAGER_SECRET;
use crate::secretmanager::types::{
    SecretResponse, WrappedCreateSecretRequest, WrappedDeleteSecretRequest,
};
use crate::transport::Transport;
use carina_plugin_sdk::protocol::types::Observation;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::json;
use std::collections::BTreeMap;

pub(crate) const VALUE: &str = "value";

const PAGE_SIZE: i64 = 100;
/// Upper bound on list pages walked to find a secret.
const MAX_PAGES: i64 = 50;

/// The vault and name an identifier stands for.
fn parse_identifier(identifier: &AppliedIdentifier) -> Result<(String, String), ProviderError> {
    match identifier.as_str().split_once('/') {
        Some((vault, name)) if !vault.is_empty() && !name.is_empty() => {
            Ok((vault.to_string(), name.to_string()))
        }
        _ => Err(invalid(format!(
            "{SECRET_MANAGER_SECRET} identifier must be <vault_id>/<name>, got {:?}",
            identifier.as_str()
        ))),
    }
}

fn identifier_of(vault_id: &str, name: &str) -> Result<AppliedIdentifier, ProviderError> {
    AppliedIdentifier::new(format!("{vault_id}/{name}"))
        .map_err(|_| invalid("vault_id and name must not be empty"))
}

/// What the API reports about a secret: its name and latest version.
struct Observed {
    name: String,
    latest_version: i64,
}

impl From<SecretResponse> for Observed {
    fn from(secret: SecretResponse) -> Self {
        Self {
            name: secret.name.to_string(),
            latest_version: secret.latest_version,
        }
    }
}

fn attributes(vault_id: &str, secret: &Observed) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("vault_id".into(), Value::String(vault_id.to_string())),
        ("name".into(), Value::String(secret.name.clone())),
        ("latest_version".into(), Value::Int(secret.latest_version)),
    ])
}

/// Find a secret by name. `Ok(None)` when the vault or the name is absent.
fn find<T: Transport>(
    provider: &SakuraProvider<T>,
    vault_id: &str,
    name: &str,
) -> Result<Option<Observed>, ApiError> {
    let client = provider.secretmanager();
    let vault = vault_id.to_string();
    for page in 0..MAX_PAGES {
        let list =
            match client.list_vault_secrets(Some(&PAGE_SIZE), Some(&(page * PAGE_SIZE)), &vault) {
                Ok(list) => list,
                Err(error) if error.is_not_found() => return Ok(None),
                Err(error) => return Err(error),
            };
        let done = list.secrets.len() < PAGE_SIZE as usize;
        if let Some(secret) = list.secrets.into_iter().find(|s| *s.name == name) {
            return Ok(Some(secret.into()));
        }
        if done {
            break;
        }
    }
    Ok(None)
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    let (vault_id, name) = parse_identifier(identifier)?;
    match find(provider, &vault_id, &name) {
        Ok(Some(secret)) => Ok(ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: attributes(&vault_id, &secret),
            },
        }),
        Ok(None) => Ok(ReadOutcome::NotFound { id: id.clone() }),
        Err(error) => Err(provider_error(SECRET_MANAGER_SECRET, &error)),
    }
}

fn store<T: Transport>(
    provider: &SakuraProvider<T>,
    vault_id: &str,
    name: &str,
    value: &str,
) -> Result<Result<Observed, ApiError>, ProviderError> {
    let body: WrappedCreateSecretRequest = request(
        SECRET_MANAGER_SECRET,
        json!({ "Secret": { "Name": name, "Value": value } }),
    )?;
    Ok(provider
        .secretmanager()
        .create_vault_secret(&vault_id.to_string(), &body)
        .map(|response| Observed {
            name: response.secret.name.to_string(),
            latest_version: i64::try_from(response.secret.latest_version.get()).unwrap_or(i64::MAX),
        }))
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let inputs = Attrs::desired(&request_.resource.attributes).and_then(|attrs| {
        Ok((
            attrs.required_string("vault_id")?,
            attrs.required_string("name")?,
            attrs.required_string(VALUE)?,
        ))
    });
    let (vault_id, name, value) = match inputs {
        Ok(inputs) => inputs,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let identifier = match identifier_of(&vault_id, &name) {
        Ok(identifier) => identifier,
        Err(error) => return Err(attempt.not_created(error)),
    };
    // Storing an existing name adds a version; never overwrite a secret
    // Carina does not manage.
    match find(provider, &vault_id, &name) {
        Ok(None) => {}
        Ok(Some(_)) => {
            return Err(attempt.not_created(invalid(format!(
                "a secret named {name:?} already exists in vault {vault_id}; import it with \
                 id = '{}' instead of creating it",
                identifier.as_str()
            ))));
        }
        Err(error) => {
            return Err(attempt.not_created(provider_error(SECRET_MANAGER_SECRET, &error)));
        }
    }
    let stored = match store(provider, &vault_id, &name, &value) {
        Ok(stored) => stored,
        Err(error) => return Err(attempt.not_created(error)),
    };
    match stored {
        Ok(secret) => Ok(attempt
            .issued(identifier, Sent::AllRequestAttributes)
            .succeeded(attributes(&vault_id, &secret))),
        Err(error) if !error.outcome_unknown() => {
            Err(attempt.not_created(provider_error(SECRET_MANAGER_SECRET, &error)))
        }
        Err(error) => {
            let issued = attempt.issued(identifier, Sent::AllRequestAttributes);
            let observation = match read(provider, id, issued.identifier()) {
                Ok(outcome) => Observation::Read(outcome),
                Err(error) => Observation::ReadFailed(error),
            };
            Err(issued
                .identifier_reported(observation, provider_error(SECRET_MANAGER_SECRET, &error)))
        }
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request_: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    let (vault_id, name) = parse_identifier(identifier)?;
    // Check every operation before the first request.
    let mut value = None;
    for op in &request_.patch.ops {
        match (op.key(), op.sent_value()) {
            (VALUE, Some(Value::String(new))) if !new.is_empty() => value = Some(new.clone()),
            (VALUE, _) => return Err(invalid("value must be a non-empty string")),
            (other, _) => {
                return Err(invalid(format!(
                    "{other} cannot be updated in place on {SECRET_MANAGER_SECRET}"
                )));
            }
        }
    }
    let secret = match value {
        Some(value) => store(provider, &vault_id, &name, &value)?
            .map_err(|error| provider_error(SECRET_MANAGER_SECRET, &error))?,
        None => find(provider, &vault_id, &name)
            .map_err(|error| provider_error(SECRET_MANAGER_SECRET, &error))?
            .ok_or_else(|| invalid(format!("secret {} no longer exists", identifier.as_str())))?,
    };
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: persisted(attributes(&vault_id, &secret)),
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
    let (vault_id, name) = parse_identifier(identifier)?;
    let body: WrappedDeleteSecretRequest =
        request(SECRET_MANAGER_SECRET, json!({ "Secret": { "Name": name } }))?;
    match provider
        .secretmanager()
        .delete_vault_secret(&vault_id, &body)
    {
        Ok(()) => Ok(DeleteOutcome::Deleted),
        Err(error) if error.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(error) => Err(provider_error(SECRET_MANAGER_SECRET, &error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_split_at_the_first_slash() {
        let identifier = AppliedIdentifier::new("110000000020/db/password").unwrap();
        assert_eq!(
            parse_identifier(&identifier).unwrap(),
            ("110000000020".into(), "db/password".into())
        );
        for bad in ["nosecret", "/name", "vault/"] {
            let identifier = AppliedIdentifier::new(bad).unwrap();
            assert!(parse_identifier(&identifier).is_err(), "{bad}");
        }
    }
}
