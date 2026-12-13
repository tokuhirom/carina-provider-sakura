//! `sakura.simple_mq.Queue`.
//!
//! A SimpleMQ queue is a common service item under `/commonserviceitem`.
//!
//! Lifecycle:
//!
//! - **Identifier**: the server-assigned resource ID (`queue_id`).
//! - **Create**: `POST /commonserviceitem` takes only the name,
//!   description and tags; the queue starts with the server's default
//!   settings. When the desired settings differ, a `PUT` follows. Once the
//!   `POST` succeeded the queue exists, so a failed `PUT` reports the
//!   identifier and lets the next plan converge the settings.
//! - **Uncertain create**: queue names are unique per account, so the
//!   queue is looked up by name and adopted when found.
//! - **Update**: `PUT` sends description, tags and settings together.
//!   The name cannot change (the API says so), so it is create-only.
//! - **Delete**: `DELETE`; an already deleted queue counts as deleted.
//!   Deleting a queue discards its messages.
//! - Not zoned: the API is served from `is1a` only and the queue is used
//!   from the SimpleMQ data plane endpoint.
//! - The queue's data-plane API key is not managed. `rotate-apikey`
//!   returns the key in its response, and Carina stores provider-populated
//!   values in plain text in state, so users issue the key with
//!   `skr simplemq-api rotate-api-key` instead (see the registry page and
//!   docs/feedback/carina.md).

use crate::SakuraProvider;
use crate::attrs::{Attrs, check_patch_keys, invalid, persisted, put_some};
use crate::errors::provider_error;
use crate::schema::SIMPLE_MQ_QUEUE;
use crate::simple_mq_queue::list_simple_mq_queues;
use crate::simple_mq_queue::types::{
    CommonServiceItem, ConfigQueueRequest, ConfigQueueRequestCommonServiceItem, CreateQueueRequest,
    CreateQueueRequestCommonServiceItem, CreateQueueRequestCommonServiceItemProvider,
    CreateQueueRequestCommonServiceItemProviderClass, QueueName, Settings,
};
use crate::transport::Transport;
use carina_plugin_sdk::protocol::types::Observation;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use std::collections::BTreeMap;

/// Server defaults, from the spec's examples and sakumock.
pub(crate) const DEFAULT_VISIBILITY_TIMEOUT_SECONDS: i64 = 30;
pub(crate) const DEFAULT_EXPIRE_SECONDS: i64 = 345_600;

/// `components.schemas.VisibilityTimeoutSeconds` bounds.
const VISIBILITY_TIMEOUT_RANGE: std::ops::RangeInclusive<i64> = 5..=900;
/// `components.schemas.ExpireSeconds` bounds.
const EXPIRE_RANGE: std::ops::RangeInclusive<i64> = 60..=1_209_600;

/// Every attribute `PUT` can change.
const UPDATABLE: [&str; 4] = [
    "description",
    "tags",
    "visibility_timeout_seconds",
    "expire_seconds",
];

/// The desired configuration of a queue.
#[derive(Debug, PartialEq)]
struct Desired {
    name: QueueName,
    description: Option<String>,
    tags: Vec<String>,
    settings: Settings,
}

fn bounded(
    attrs: &Attrs,
    key: &str,
    default: i64,
    range: std::ops::RangeInclusive<i64>,
) -> Result<i64, ProviderError> {
    let value = attrs.int(key)?.unwrap_or(default);
    if range.contains(&value) {
        Ok(value)
    } else {
        Err(invalid(format!(
            "{key} must be between {} and {}, got {value}",
            range.start(),
            range.end()
        )))
    }
}

fn desired(attrs: &Attrs) -> Result<Desired, ProviderError> {
    let name = attrs.required_string("name")?;
    let name = QueueName::try_from(name.as_str()).map_err(|_| {
        invalid(format!(
            "name must be 5 to 64 letters, digits and single hyphens between them, got {name:?}"
        ))
    })?;
    Ok(Desired {
        name,
        description: attrs.string("description")?.filter(|d| !d.is_empty()),
        tags: attrs.string_list("tags")?.unwrap_or_default(),
        settings: Settings {
            visibility_timeout_seconds: bounded(
                attrs,
                "visibility_timeout_seconds",
                DEFAULT_VISIBILITY_TIMEOUT_SECONDS,
                VISIBILITY_TIMEOUT_RANGE,
            )?
            .into(),
            expire_seconds: bounded(
                attrs,
                "expire_seconds",
                DEFAULT_EXPIRE_SECONDS,
                EXPIRE_RANGE,
            )?
            .into(),
        },
    })
}

fn create_request(desired: &Desired) -> CreateQueueRequest {
    CreateQueueRequest {
        common_service_item: CreateQueueRequestCommonServiceItem {
            name: desired.name.clone(),
            description: desired.description.clone(),
            provider: CreateQueueRequestCommonServiceItemProvider {
                class: CreateQueueRequestCommonServiceItemProviderClass::Simplemq,
            },
            tags: desired.tags.clone(),
            icon: None,
        },
    }
}

fn config_request(desired: &Desired) -> ConfigQueueRequest {
    ConfigQueueRequest {
        common_service_item: ConfigQueueRequestCommonServiceItem {
            // An empty description clears it; omitting it would keep it.
            description: Some(desired.description.clone().unwrap_or_default()),
            settings: desired.settings,
            tags: desired.tags.clone(),
            icon: None,
        },
    }
}

/// Whether the queue already has the desired mutable configuration.
fn configured(item: &CommonServiceItem, desired: &Desired) -> bool {
    item.settings == desired.settings
        && item.description.as_deref().filter(|d| !d.is_empty()) == desired.description.as_deref()
        && item.tags == desired.tags
}

/// Observed attributes of a queue.
pub(crate) fn attributes(item: &CommonServiceItem) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::from([
        ("name".into(), Value::String(item.name.clone())),
        ("queue_id".into(), Value::String(item.id.to_string())),
        (
            "visibility_timeout_seconds".into(),
            Value::Int(*item.settings.visibility_timeout_seconds),
        ),
        (
            "expire_seconds".into(),
            Value::Int(*item.settings.expire_seconds),
        ),
        (
            "created_at".into(),
            Value::String(item.created_at.to_rfc3339()),
        ),
    ]);
    // A missing, null and empty description all mean "none".
    put_some(
        &mut map,
        "description",
        item.description
            .clone()
            .filter(|d| !d.is_empty())
            .map(Value::String),
    );
    // A missing and an empty list both mean "no tags".
    if !item.tags.is_empty() {
        map.insert("tags".into(), Value::StringList(item.tags.clone()));
    }
    map
}

fn identifier_of(item: &CommonServiceItem) -> Result<AppliedIdentifier, ProviderError> {
    AppliedIdentifier::new(item.id.to_string()).map_err(|_| invalid("the API returned an empty ID"))
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    match provider
        .simple_mq_queue()
        .read_queue(&identifier.as_str().to_string())
    {
        Ok(response) => Ok(ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: attributes(&response.common_service_item),
            },
        }),
        Err(error) if error.is_not_found() => Ok(ReadOutcome::NotFound { id: id.clone() }),
        Err(error) => Err(provider_error(SIMPLE_MQ_QUEUE, &error)),
    }
}

/// Find the queue an uncertain create may have made. Names are unique.
fn find_by_name<T: Transport>(
    provider: &SakuraProvider<T>,
    name: &str,
) -> Option<CommonServiceItem> {
    let list =
        list_simple_mq_queues(&provider.transport, &provider.simple_mq_queue_endpoint).ok()?;
    list.common_service_items
        .into_iter()
        .find(|item| item.status.queue_name == name || item.name == name)
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    request: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let desired = match Attrs::desired(&request.resource.attributes).and_then(|a| desired(&a)) {
        Ok(desired) => desired,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let client = provider.simple_mq_queue();
    let created = match client.create_queue(&create_request(&desired)) {
        Ok(response) => response.common_service_item,
        Err(error) if !error.outcome_unknown() => {
            return Err(attempt.not_created(provider_error(SIMPLE_MQ_QUEUE, &error)));
        }
        Err(error) => match find_by_name(provider, &desired.name) {
            Some(item) => item,
            None => {
                return Err(attempt.not_created(
                    ProviderError::api_error(format!(
                        "the create request may have reached SAKURA Cloud ({error}); check \
                         for a SimpleMQ queue named {:?} before retrying",
                        *desired.name
                    ))
                    .for_provider(crate::PROVIDER_NAME)
                    .with_operation(format!("{SIMPLE_MQ_QUEUE}.createQueue")),
                ));
            }
        },
    };
    let identifier = match identifier_of(&created) {
        Ok(identifier) => identifier,
        Err(error) => return Err(attempt.not_created(error)),
    };
    if configured(&created, &desired) {
        return Ok(attempt
            .issued(identifier, Sent::AllRequestAttributes)
            .succeeded(attributes(&created)));
    }
    // The queue exists from here on; settings need a second request.
    let issued = attempt.issued(identifier, Sent::only(["name", "description", "tags"]));
    match client.update_queue(&created.id.to_string(), &config_request(&desired)) {
        Ok(response) => Ok(issued.succeeded(attributes(&response.common_service_item))),
        Err(error) => {
            let observation = match read(provider, id, issued.identifier()) {
                Ok(outcome) => Observation::Read(outcome),
                Err(error) => Observation::ReadFailed(error),
            };
            Err(issued.identifier_reported(observation, provider_error(SIMPLE_MQ_QUEUE, &error)))
        }
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    check_patch_keys(SIMPLE_MQ_QUEUE, &request, &UPDATABLE)?;
    let state = request.state_after_patch();
    let desired = desired(&Attrs::persisted(&state.attributes)?)?;
    let response = provider
        .simple_mq_queue()
        .update_queue(&identifier.as_str().to_string(), &config_request(&desired))
        .map_err(|error| provider_error(SIMPLE_MQ_QUEUE, &error))?;
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: persisted(attributes(&response.common_service_item)),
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
        .simple_mq_queue()
        .delete_queue(&identifier.as_str().to_string())
    {
        Ok(_) => Ok(DeleteOutcome::Deleted),
        Err(error) if error.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(error) => Err(provider_error(SIMPLE_MQ_QUEUE, &error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(entries: &[(&str, Value)]) -> BTreeMap<String, Value> {
        entries
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect()
    }

    #[test]
    fn settings_default_to_the_server_defaults() {
        let desired =
            desired(&Attrs::desired(&attrs(&[("name", Value::String("jobs".repeat(2)))])).unwrap())
                .unwrap();
        assert_eq!(*desired.settings.visibility_timeout_seconds, 30);
        assert_eq!(*desired.settings.expire_seconds, 345_600);
        assert!(desired.tags.is_empty());
        assert_eq!(desired.description, None);
    }

    #[test]
    fn names_follow_the_api_pattern() {
        for name in ["jobs", "-jobs-queue", "jobs--queue", "jobs_queue", ""] {
            let attributes = attrs(&[("name", Value::String(name.into()))]);
            assert!(
                desired(&Attrs::desired(&attributes).unwrap()).is_err(),
                "{name:?} must be rejected"
            );
        }
        let attributes = attrs(&[("name", Value::String("my-own-queue-00".into()))]);
        assert!(desired(&Attrs::desired(&attributes).unwrap()).is_ok());
    }

    #[test]
    fn settings_are_range_checked() {
        for (key, value) in [
            ("visibility_timeout_seconds", 4),
            ("visibility_timeout_seconds", 901),
            ("expire_seconds", 59),
            ("expire_seconds", 1_209_601),
        ] {
            let attributes = attrs(&[
                ("name", Value::String("jobs-queue".into())),
                (key, Value::Int(value)),
            ]);
            let error = desired(&Attrs::desired(&attributes).unwrap()).unwrap_err();
            assert!(
                format!("{error:?}").starts_with("InvalidInput("),
                "{key} = {value}: {error:?}"
            );
        }
    }

    #[test]
    fn config_request_clears_a_removed_description() {
        let attributes = attrs(&[("name", Value::String("jobs-queue".into()))]);
        let request = config_request(&desired(&Attrs::desired(&attributes).unwrap()).unwrap());
        assert_eq!(request.common_service_item.description.as_deref(), Some(""));
    }
}
