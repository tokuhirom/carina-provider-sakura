//! `sakura.simple_notification.Destination`, `.Group` and `.Routing`.
//!
//! All three are common service items under `/commonserviceitem` that
//! differ only in `Provider.Class` and `Settings`, so one module serves
//! them, parameterised by [`Kind`].
//!
//! Lifecycle:
//!
//! - **Identifier**: the server-assigned resource ID (`destination_id`,
//!   `group_id`, `routing_id`).
//! - **Create**: `POST /commonserviceitem` with the class and settings.
//! - **Update**: `PUT` sends name, description, tags and settings
//!   together; every attribute changes in place.
//! - **Delete**: `DELETE`; an already deleted item counts as deleted.
//! - **Uncertain create**: names are not unique, so the provider adopts an
//!   item only when exactly one item of the class matches the request.
//! - Icons are not managed: requests send `Icon: null`, which clears an
//!   icon set in the control panel.
//! - Routing priority is not managed. The spec makes the server-assigned
//!   `PriorityRank` required in requests too, so create sends `1` (as the
//!   Terraform provider does) and update sends back the observed rank.
//!   Ranks change with `PUT .../routing/reorder`, outside this resource.

use crate::SakuraProvider;
use crate::attrs::{Attrs, check_patch_keys, invalid, non_empty, persisted, request};
use crate::errors::provider_error;
use crate::schema::{
    SIMPLE_NOTIFICATION_DESTINATION, SIMPLE_NOTIFICATION_GROUP, SIMPLE_NOTIFICATION_ROUTING,
};
use crate::simple_notification::list_items;
use crate::simple_notification::types::{
    CommonServiceItem, CommonServiceItemSettings, PostCommonServiceItemRequest,
    PutCommonServiceItemRequest,
};
use crate::transport::Transport;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// Destination types (`CommonServiceItemDestinationSettings.Type`).
pub(crate) const DESTINATION_TYPES: [&str; 2] = ["email", "webhook"];

/// Attributes every kind updates in place.
const COMMON: [&str; 3] = ["name", "description", "tags"];

/// Which Simple Notification resource a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Destination,
    Group,
    Routing,
}

impl Kind {
    pub(crate) fn of(resource_type: &str) -> Option<Self> {
        match resource_type {
            SIMPLE_NOTIFICATION_DESTINATION => Some(Self::Destination),
            SIMPLE_NOTIFICATION_GROUP => Some(Self::Group),
            SIMPLE_NOTIFICATION_ROUTING => Some(Self::Routing),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::Destination => SIMPLE_NOTIFICATION_DESTINATION,
            Self::Group => SIMPLE_NOTIFICATION_GROUP,
            Self::Routing => SIMPLE_NOTIFICATION_ROUTING,
        }
    }

    /// `Provider.Class`.
    fn class(self) -> &'static str {
        match self {
            Self::Destination => "saknoticedestination",
            Self::Group => "saknoticegroup",
            Self::Routing => "saknoticerouting",
        }
    }

    /// The attribute that holds the resource ID.
    pub(crate) fn id_attribute(self) -> &'static str {
        match self {
            Self::Destination => "destination_id",
            Self::Group => "group_id",
            Self::Routing => "routing_id",
        }
    }

    /// Class-specific attributes, all updatable in place.
    fn settings_attributes(self) -> &'static [&'static str] {
        match self {
            Self::Destination => &["type", "value"],
            Self::Group => &["destinations"],
            Self::Routing => &["source_id", "match_labels", "target_group_id"],
        }
    }
}

#[derive(Debug, PartialEq)]
struct Desired {
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    /// `Settings` as the API spells it.
    settings: Json,
}

/// The spec's ID patterns: `^[0-9]{12}$` for resource IDs (`exact`) and
/// `^[0-9]{1,12}$` for routing references.
fn check_id(key: &str, value: &str, exact: bool) -> Result<(), ProviderError> {
    let digits = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
    if exact && digits && value.len() == 12 {
        Ok(())
    } else if exact {
        Err(invalid(format!(
            "{key} must be a 12-digit ID, got {value:?}"
        )))
    } else if digits && value.len() <= 12 {
        Ok(())
    } else {
        Err(invalid(format!(
            "{key} must be 1 to 12 digits, got {value:?}"
        )))
    }
}

fn settings(kind: Kind, attrs: &Attrs) -> Result<Json, ProviderError> {
    match kind {
        Kind::Destination => {
            let ty = attrs.required_string("type")?;
            if !DESTINATION_TYPES.contains(&ty.as_str()) {
                return Err(invalid(format!(
                    "type must be email or webhook, got {ty:?}"
                )));
            }
            Ok(json!({ "Type": ty, "Value": attrs.required_string("value")? }))
        }
        Kind::Group => {
            let destinations = attrs.string_list("destinations")?.unwrap_or_default();
            for destination in &destinations {
                check_id("destinations", destination, true)?;
            }
            Ok(json!({ "Destinations": destinations }))
        }
        Kind::Routing => {
            let source_id = attrs.required_string("source_id")?;
            check_id("source_id", &source_id, false)?;
            let target_group_id = attrs.required_string("target_group_id")?;
            check_id("target_group_id", &target_group_id, false)?;
            let mut labels = Vec::new();
            for label in attrs.object_list("match_labels")?.unwrap_or_default() {
                let name = label.required_string("name")?;
                let value = label.required_string("value")?;
                if name.len() > 64
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                {
                    return Err(invalid(format!(
                        "match label names are up to 64 letters, digits, '_' and '-', got \
                         {name:?}"
                    )));
                }
                if value.len() > 64 || !value.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
                    return Err(invalid(format!(
                        "match label values are up to 64 printable ASCII characters, got \
                         {value:?}"
                    )));
                }
                labels.push(json!({ "Name": name, "Value": value }));
            }
            // Required in requests by the spec although the server assigns
            // it; see the module documentation.
            let rank = attrs
                .int("priority_rank")?
                .filter(|rank| *rank > 0)
                .unwrap_or(1);
            Ok(json!({
                "SourceID": source_id,
                "MatchLabels": labels,
                "TargetGroupID": target_group_id,
                "PriorityRank": rank,
            }))
        }
    }
}

fn desired(kind: Kind, attrs: &Attrs) -> Result<Desired, ProviderError> {
    Ok(Desired {
        name: attrs.required_string("name")?,
        description: attrs.string("description")?.filter(|d| !d.is_empty()),
        tags: attrs.string_list("tags")?.unwrap_or_default(),
        settings: settings(kind, attrs)?,
    })
}

/// The fields `POST` and `PUT` share.
fn item_body(desired: &Desired) -> serde_json::Map<String, Json> {
    let Json::Object(map) = json!({
        "Name": desired.name,
        // An empty description clears it.
        "Description": desired.description.clone().unwrap_or_default(),
        "Tags": desired.tags,
        "Icon": null,
        "Settings": desired.settings,
    }) else {
        unreachable!("a JSON object literal")
    };
    map
}

fn create_request(
    kind: Kind,
    desired: &Desired,
) -> Result<PostCommonServiceItemRequest, ProviderError> {
    let mut item = item_body(desired);
    item.insert("Provider".into(), json!({ "Class": kind.class() }));
    item.insert(
        "ServiceClass".into(),
        json!(format!("cloud/{}/2", kind.class())),
    );
    request(kind.resource_type(), json!({ "CommonServiceItem": item }))
}

fn update_request(
    kind: Kind,
    desired: &Desired,
) -> Result<PutCommonServiceItemRequest, ProviderError> {
    request(
        kind.resource_type(),
        json!({ "CommonServiceItem": item_body(desired) }),
    )
}

/// Observed attributes of an item.
pub(crate) fn attributes(
    kind: Kind,
    item: &CommonServiceItem,
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let mut map = BTreeMap::from([
        ("name".into(), Value::String(item.name.clone())),
        (kind.id_attribute().into(), Value::String(item.id.clone())),
        (
            "created_at".into(),
            Value::String(item.created_at.to_rfc3339()),
        ),
    ]);
    if let Some(description) = non_empty(&item.description) {
        map.insert("description".into(), description);
    }
    // A missing and an empty list both mean "no tags".
    if !item.tags.is_empty() {
        map.insert("tags".into(), Value::StringList(item.tags.clone()));
    }
    match (kind, &item.settings) {
        (Kind::Destination, CommonServiceItemSettings::DestinationSettings(settings)) => {
            map.insert("type".into(), Value::String(settings.type_.to_string()));
            map.insert("value".into(), Value::String(settings.value.clone()));
        }
        (Kind::Group, CommonServiceItemSettings::GroupSettings(settings)) => {
            map.insert(
                "destinations".into(),
                Value::StringList(
                    settings
                        .destinations
                        .iter()
                        .map(|id| id.to_string())
                        .collect(),
                ),
            );
        }
        (Kind::Routing, CommonServiceItemSettings::RoutingSettings(settings)) => {
            map.insert(
                "source_id".into(),
                Value::String(settings.source_id.to_string()),
            );
            map.insert(
                "target_group_id".into(),
                Value::String(settings.target_group_id.to_string()),
            );
            // An empty list means "no labels", like an omitted attribute.
            if !settings.match_labels.is_empty() {
                map.insert(
                    "match_labels".into(),
                    Value::List(
                        settings
                            .match_labels
                            .iter()
                            .map(|label| {
                                Value::Map(BTreeMap::from([
                                    ("name".into(), Value::String(label.name.to_string())),
                                    ("value".into(), Value::String(label.value.to_string())),
                                ]))
                            })
                            .collect(),
                    ),
                );
            }
            map.insert(
                "priority_rank".into(),
                Value::Int(i64::try_from(settings.priority_rank.get()).unwrap_or(i64::MAX)),
            );
        }
        _ => {
            return Err(invalid(format!(
                "{} is a {}, not a {}",
                item.id,
                item.provider.class,
                kind.resource_type()
            )));
        }
    }
    Ok(map)
}

/// Settings without the server-managed fields, for comparison.
fn comparable_settings(mut settings: Json) -> Json {
    if let Json::Object(map) = &mut settings {
        map.remove("PriorityRank");
        map.remove("Disabled");
    }
    settings
}

fn matches(item: &CommonServiceItem, desired: &Desired) -> bool {
    item.name == desired.name
        && item.description.as_str() == desired.description.as_deref().unwrap_or_default()
        && item.tags == desired.tags
        && serde_json::to_value(&item.settings)
            .map(comparable_settings)
            .is_ok_and(|settings| settings == comparable_settings(desired.settings.clone()))
}

fn find_created<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    desired: &Desired,
) -> Option<CommonServiceItem> {
    let list = list_items(
        &provider.transport,
        &provider.simple_notification_endpoint,
        kind.class(),
    )
    .ok()?;
    let mut found: Vec<_> = list
        .common_service_items
        .into_iter()
        .filter(|item| matches(item, desired))
        .collect();
    match found.len() {
        1 => found.pop(),
        _ => None,
    }
}

fn path_id<I: for<'a> TryFrom<&'a str>>(
    identifier: &AppliedIdentifier,
) -> Result<I, ProviderError> {
    I::try_from(identifier.as_str()).map_err(|_| {
        invalid(format!(
            "{:?} is not a SAKURA Cloud resource ID",
            identifier.as_str()
        ))
    })
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    match provider
        .simple_notification()
        .read_common_service_item(&path_id(identifier)?)
    {
        Ok(response) => Ok(ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: attributes(kind, &response.common_service_item)?,
            },
        }),
        Err(error) if error.is_not_found() => Ok(ReadOutcome::NotFound { id: id.clone() }),
        Err(error) => Err(provider_error(kind.resource_type(), &error)),
    }
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let built = Attrs::desired(&request_.resource.attributes)
        .and_then(|attrs| desired(kind, &attrs))
        .and_then(|desired| Ok((create_request(kind, &desired)?, desired)));
    let (body, desired) = match built {
        Ok(built) => built,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let item = match provider
        .simple_notification()
        .create_common_service_item(&body)
    {
        Ok(response) => response.common_service_item,
        Err(error) if !error.outcome_unknown() => {
            return Err(attempt.not_created(provider_error(kind.resource_type(), &error)));
        }
        Err(error) => match find_created(provider, kind, &desired) {
            Some(item) => item,
            None => {
                return Err(attempt.not_created(
                    ProviderError::api_error(format!(
                        "the create request may have reached SAKURA Cloud ({error}); check \
                         for a {} named {:?} before retrying",
                        kind.resource_type(),
                        desired.name
                    ))
                    .for_provider(crate::PROVIDER_NAME)
                    .with_operation(format!("{}.createCommonServiceItem", kind.resource_type())),
                ));
            }
        },
    };
    let identifier = match AppliedIdentifier::new(item.id.clone()) {
        Ok(identifier) => identifier,
        Err(_) => return Err(attempt.not_created(invalid("the API returned an empty ID"))),
    };
    let issued = attempt.issued(identifier, Sent::AllRequestAttributes);
    match attributes(kind, &item) {
        Ok(attributes) => Ok(issued.succeeded(attributes)),
        Err(error) => Err(issued.identifier_reported(
            carina_plugin_sdk::protocol::types::Observation::ReadFailed(error.clone()),
            error,
        )),
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request_: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    let updatable: Vec<&str> = COMMON
        .iter()
        .chain(kind.settings_attributes())
        .copied()
        .collect();
    check_patch_keys(kind.resource_type(), &request_, &updatable)?;
    let state = request_.state_after_patch();
    let desired = desired(kind, &Attrs::persisted(&state.attributes)?)?;
    let response = provider
        .simple_notification()
        .update_common_service_item(&path_id(identifier)?, &update_request(kind, &desired)?)
        .map_err(|error| provider_error(kind.resource_type(), &error))?;
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: persisted(attributes(kind, &response.common_service_item)?),
            },
        },
    ))
}

pub(crate) fn delete<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    identifier: &AppliedIdentifier,
) -> Result<DeleteOutcome<Never>, ProviderError> {
    match provider
        .simple_notification()
        .delete_common_service_item(&path_id(identifier)?)
    {
        Ok(_) => Ok(DeleteOutcome::Deleted),
        Err(error) if error.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(error) => Err(provider_error(kind.resource_type(), &error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(value: Json) -> Attrs {
        let Json::Object(map) = value else { panic!() };
        let attributes: BTreeMap<String, Value> = map
            .into_iter()
            .map(|(key, value)| (key, serde_json::from_value(value).unwrap()))
            .collect();
        Attrs::desired(&attributes).unwrap()
    }

    fn assert_invalid(result: Result<Desired, ProviderError>) {
        let error = result.unwrap_err();
        assert!(
            format!("{error:?}").starts_with("InvalidInput("),
            "{error:?}"
        );
    }

    #[test]
    fn destination_requests_follow_the_spec() {
        let desired = desired(
            Kind::Destination,
            &attrs(json!({"name": "ops", "type": "email", "value": "ops@example.com"})),
        )
        .unwrap();
        let body = create_request(Kind::Destination, &desired).unwrap();
        let body = serde_json::to_value(body).unwrap();
        assert_eq!(
            body["CommonServiceItem"]["Provider"]["Class"],
            "saknoticedestination"
        );
        assert_eq!(
            body["CommonServiceItem"]["ServiceClass"],
            "cloud/saknoticedestination/2"
        );
        assert_eq!(body["CommonServiceItem"]["Description"], "");
        assert!(body["CommonServiceItem"]["Icon"].is_null());
        assert_eq!(body["CommonServiceItem"]["Settings"]["Type"], "email");
        update_request(Kind::Destination, &desired).unwrap();
    }

    #[test]
    fn destination_type_is_checked() {
        assert_invalid(desired(
            Kind::Destination,
            &attrs(json!({"name": "ops", "type": "sms", "value": "x"})),
        ));
    }

    #[test]
    fn group_destinations_are_resource_ids() {
        assert_invalid(desired(
            Kind::Group,
            &attrs(json!({"name": "ops", "destinations": ["12345"]})),
        ));
        let desired = desired(
            Kind::Group,
            &attrs(json!({"name": "ops", "destinations": ["123456789012"]})),
        )
        .unwrap();
        create_request(Kind::Group, &desired).unwrap();
    }

    #[test]
    fn routing_sends_the_observed_rank_or_one() {
        let new = desired(
            Kind::Routing,
            &attrs(json!({
                "name": "alerts",
                "source_id": "2",
                "target_group_id": "123456789012",
                "match_labels": [{"name": "env", "value": "prod"}],
            })),
        )
        .unwrap();
        assert_eq!(new.settings["PriorityRank"], 1);
        create_request(Kind::Routing, &new).unwrap();
        let existing = desired(
            Kind::Routing,
            &attrs(json!({
                "name": "alerts",
                "source_id": "2",
                "target_group_id": "123456789012",
                "priority_rank": 7,
            })),
        )
        .unwrap();
        assert_eq!(existing.settings["PriorityRank"], 7);
        assert_eq!(existing.settings["MatchLabels"], json!([]));
        update_request(Kind::Routing, &existing).unwrap();
    }

    #[test]
    fn routing_labels_are_checked() {
        assert_invalid(desired(
            Kind::Routing,
            &attrs(json!({
                "name": "alerts",
                "source_id": "2",
                "target_group_id": "123456789012",
                "match_labels": [{"name": "bad name", "value": "prod"}],
            })),
        ));
    }

    #[test]
    fn settings_compare_without_server_fields() {
        assert_eq!(
            comparable_settings(json!({"Type": "email", "Value": "a", "Disabled": false})),
            comparable_settings(json!({"Type": "email", "Value": "a"}))
        );
    }
}
