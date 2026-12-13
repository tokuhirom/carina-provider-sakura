//! `sakura.kms.Key`.
//!
//! Lifecycle:
//!
//! - **Identifier**: the server-assigned resource ID (`key_id`).
//! - **Create**: `POST /kms/keys` makes a generated (not imported) key,
//!   which starts `active`. A different desired `status` takes a second
//!   request (`POST .../status`); once the key exists, a failure there
//!   reports the identifier so Carina tracks the key.
//! - **Update**: `PUT` changes name, description and tags; `POST
//!   .../status` changes `status`.
//! - **Delete**: KMS cannot delete a key at once. Delete schedules the
//!   destruction (`POST .../schedule-destruction`) with the API's default
//!   and minimum of 7 days. Carina passes no attributes to delete, so the
//!   waiting period cannot be configured per key. The schema prevents
//!   destroy by default, because data encrypted with a destroyed key is
//!   lost.
//! - **Read**: a key that is `pending_destruction` or `destroyed` is
//!   reported as not found: it is gone as far as the configuration is
//!   concerned.
//! - **Uncertain create**: names are not unique, so the provider adopts a
//!   key only when exactly one key matches name, description and tags.
//! - Not managed: importing key material (`PlainKey`) and rotation.

use crate::SakuraProvider;
use crate::attrs::{
    Attrs, check_patch_keys, invalid, non_empty, observed_tags, persisted, request,
};
use crate::errors::provider_error;
use crate::kms::types::{
    ChangeKeyStateRequestStatus, Key, KeyStatus, WrappedChangeKeyStateRequest,
    WrappedCreateKeyRequest, WrappedKeyRequest, WrappedScheduleDestructionKeyRequest,
};
use crate::openapi_runtime::ApiError;
use crate::schema::KMS_KEY;
use crate::transport::Transport;
use carina_plugin_sdk::protocol::types::Observation;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::json;
use std::collections::BTreeMap;

/// Statuses a user can set (`ChangeKeyStateRequest.Status`).
pub(crate) const STATUSES: [&str; 3] = ["active", "restricted", "suspended"];

/// Days between scheduling and destruction: the spec's default and minimum.
const PENDING_DAYS: i64 = 7;

const UPDATABLE: [&str; 4] = ["name", "description", "tags", "status"];

/// Upper bound on list pages walked while recovering an uncertain create.
const MAX_RECOVERY_PAGES: i64 = 20;
const PAGE_SIZE: i64 = 100;

#[derive(Debug, PartialEq)]
struct Desired {
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    status: ChangeKeyStateRequestStatus,
}

fn status(value: &str) -> Result<ChangeKeyStateRequestStatus, ProviderError> {
    value.parse::<ChangeKeyStateRequestStatus>().map_err(|_| {
        invalid(format!(
            "status must be one of {}, got {value:?}",
            STATUSES.join(", ")
        ))
    })
}

fn desired(attrs: &Attrs) -> Result<Desired, ProviderError> {
    Ok(Desired {
        name: attrs.required_string("name")?,
        description: attrs.string("description")?.filter(|d| !d.is_empty()),
        tags: attrs.string_list("tags")?.unwrap_or_default(),
        status: match attrs.string("status")? {
            Some(value) => status(&value)?,
            None => ChangeKeyStateRequestStatus::Active,
        },
    })
}

fn key_request(desired: &Desired) -> serde_json::Value {
    json!({
        "Name": desired.name,
        // An empty description clears it; omitting it would keep it.
        "Description": desired.description.clone().unwrap_or_default(),
        "Tags": desired.tags,
    })
}

fn status_name(status: KeyStatus) -> &'static str {
    match status {
        KeyStatus::Active => "active",
        KeyStatus::Restricted => "restricted",
        KeyStatus::Suspended => "suspended",
        KeyStatus::PendingDestruction => "pending_destruction",
        KeyStatus::Destroyed => "destroyed",
    }
}

fn is_gone(key: &Key) -> bool {
    matches!(
        key.status,
        KeyStatus::PendingDestruction | KeyStatus::Destroyed
    )
}

fn has_status(key: &Key, status: ChangeKeyStateRequestStatus) -> bool {
    status_name(key.status) == status.to_string()
}

/// Observed attributes of a key.
pub(crate) fn attributes(key: &Key) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::from([
        ("name".into(), Value::String(key.name.to_string())),
        ("key_id".into(), Value::String(key.id.clone())),
        (
            "status".into(),
            Value::String(status_name(key.status).into()),
        ),
        ("latest_version".into(), Value::Int(key.latest_version)),
        ("created_at".into(), Value::String(key.created_at.0.clone())),
    ]);
    if let Some(description) = non_empty(&key.description) {
        map.insert("description".into(), description);
    }
    if let Some(tags) = observed_tags(key.tags.as_ref()) {
        map.insert("tags".into(), tags);
    }
    map
}

fn matches(key: &Key, desired: &Desired) -> bool {
    *key.name == desired.name
        && non_empty(&key.description) == desired.description.clone().map(Value::String)
        && key
            .tags
            .as_ref()
            .map(|tags| tags.iter().map(|tag| (**tag).clone()).collect::<Vec<_>>())
            .unwrap_or_default()
            == desired.tags
}

/// Find the key an uncertain create may have made: exactly one usable key
/// with the requested name, description and tags.
fn find_created<T: Transport>(provider: &SakuraProvider<T>, desired: &Desired) -> Option<Key> {
    let client = provider.kms();
    let mut found = Vec::new();
    for page in 0..MAX_RECOVERY_PAGES {
        let list = client
            .list_keys(Some(&PAGE_SIZE), Some(&(page * PAGE_SIZE)))
            .ok()?;
        let done = list.keys.len() < PAGE_SIZE as usize;
        found.extend(
            list.keys
                .into_iter()
                .filter(|key| !is_gone(key) && matches(key, desired)),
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

fn read_key<T: Transport>(
    provider: &SakuraProvider<T>,
    identifier: &AppliedIdentifier,
) -> Result<Option<Key>, ApiError> {
    match provider.kms().read_key(&identifier.as_str().to_string()) {
        Ok(response) if is_gone(&response.key) => Ok(None),
        Ok(response) => Ok(Some(response.key)),
        Err(error) if error.is_not_found() => Ok(None),
        Err(error) => Err(error),
    }
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    match read_key(provider, identifier) {
        Ok(Some(key)) => Ok(ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: attributes(&key),
            },
        }),
        Ok(None) => Ok(ReadOutcome::NotFound { id: id.clone() }),
        Err(error) => Err(provider_error(KMS_KEY, &error)),
    }
}

fn change_status<T: Transport>(
    provider: &SakuraProvider<T>,
    key_id: &str,
    status: ChangeKeyStateRequestStatus,
) -> Result<(), ApiError> {
    provider
        .kms()
        .change_key_status(
            &key_id.to_string(),
            &WrappedChangeKeyStateRequest {
                key: crate::kms::types::ChangeKeyStateRequest { status },
            },
        )
        .map(|_| ())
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
            let body: WrappedCreateKeyRequest =
                request(KMS_KEY, json!({ "Key": key_request(&desired) }))?;
            Ok((desired, body))
        });
    let (desired, body) = match built {
        Ok(built) => built,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let key_id = match provider.kms().create_key(&body) {
        Ok(response) => response.key.id,
        Err(error) if !error.outcome_unknown() => {
            return Err(attempt.not_created(provider_error(KMS_KEY, &error)));
        }
        Err(error) => match find_created(provider, &desired) {
            Some(key) => key.id,
            None => {
                return Err(attempt.not_created(
                    ProviderError::api_error(format!(
                        "the create request may have reached SAKURA Cloud ({error}); check \
                         for a KMS key named {:?} before retrying",
                        desired.name
                    ))
                    .for_provider(crate::PROVIDER_NAME)
                    .with_operation(format!("{KMS_KEY}.createKey")),
                ));
            }
        },
    };
    let identifier = match AppliedIdentifier::new(key_id.clone()) {
        Ok(identifier) => identifier,
        Err(_) => return Err(attempt.not_created(invalid("the API returned an empty key ID"))),
    };
    let sent = if desired.status == ChangeKeyStateRequestStatus::Active {
        Sent::AllRequestAttributes
    } else {
        Sent::only(["name", "description", "tags"])
    };
    let issued = attempt.issued(identifier, sent);
    let result = (|| {
        if desired.status != ChangeKeyStateRequestStatus::Active {
            change_status(provider, &key_id, desired.status)?;
        }
        read_key(provider, issued.identifier())
    })();
    match result {
        Ok(Some(key)) if has_status(&key, desired.status) => Ok(issued.succeeded(attributes(&key))),
        Ok(_) | Err(_) => {
            let error = match result {
                Err(error) => provider_error(KMS_KEY, &error),
                Ok(_) => invalid(format!(
                    "the key was created but does not have status {}",
                    desired.status
                )),
            };
            let observation = match read(provider, id, issued.identifier()) {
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
    check_patch_keys(KMS_KEY, &request_, &UPDATABLE)?;
    let changes_settings = request_.patch.ops.iter().any(|op| op.key() != "status");
    let changes_status = request_.patch.ops.iter().any(|op| op.key() == "status");
    let state = request_.state_after_patch();
    let desired = desired(&Attrs::persisted(&state.attributes)?)?;
    let key_id = identifier.as_str().to_string();
    let error = |error: ApiError| provider_error(KMS_KEY, &error);
    if changes_settings {
        let body: WrappedKeyRequest = request(KMS_KEY, json!({ "Key": key_request(&desired) }))?;
        provider.kms().update_key(&key_id, &body).map_err(error)?;
    }
    if changes_status {
        change_status(provider, &key_id, desired.status).map_err(error)?;
    }
    let key = read_key(provider, identifier)
        .map_err(error)?
        .ok_or_else(|| invalid(format!("KMS key {key_id} disappeared during the update")))?;
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: persisted(attributes(&key)),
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
    // A key already scheduled for destruction (or destroyed) is deleted.
    if read_key(provider, identifier)
        .map_err(|error| provider_error(KMS_KEY, &error))?
        .is_none()
    {
        return Ok(DeleteOutcome::Deleted);
    }
    match provider.kms().schedule_key_destruction(
        &identifier.as_str().to_string(),
        &WrappedScheduleDestructionKeyRequest {
            key: crate::kms::types::ScheduleDestructionKeyRequest {
                pending_days: PENDING_DAYS,
            },
        },
    ) {
        Ok(_) => Ok(DeleteOutcome::Deleted),
        Err(error) if error.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(error) => Err(provider_error(KMS_KEY, &error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_status_parses() {
        for value in STATUSES {
            assert_eq!(status(value).unwrap().to_string(), value);
        }
        assert!(status("pending_destruction").is_err());
        assert!(status("deleted").is_err());
    }

    #[test]
    fn status_defaults_to_active() {
        let attributes = BTreeMap::from([("name".into(), Value::String("app".into()))]);
        let desired = desired(&Attrs::desired(&attributes).unwrap()).unwrap();
        assert_eq!(desired.status, ChangeKeyStateRequestStatus::Active);
        assert_eq!(desired.description, None);
        assert!(desired.tags.is_empty());
    }

    #[test]
    fn names_are_checked_by_the_generated_type() {
        let desired = Desired {
            name: "k".repeat(256),
            description: None,
            tags: Vec::new(),
            status: ChangeKeyStateRequestStatus::Active,
        };
        let error =
            request::<WrappedCreateKeyRequest>(KMS_KEY, json!({ "Key": key_request(&desired) }))
                .unwrap_err();
        assert!(
            format!("{error:?}").starts_with("InvalidInput("),
            "{error:?}"
        );
    }
}
