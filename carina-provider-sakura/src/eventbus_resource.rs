//! `sakura.eventbus.ProcessConfiguration`, `.Schedule` and `.Trigger`.
//!
//! All three are common service items under `/commonserviceitem` that
//! differ only in `Provider.Class` and `Settings`, so one module serves
//! them, parameterised by [`Kind`].
//!
//! Lifecycle:
//!
//! - **Identifier**: the server-assigned resource ID
//!   (`process_configuration_id`, `schedule_id`, `trigger_id`).
//! - **Create**: `POST /commonserviceitem` with the class and settings. A
//!   process configuration's credentials follow with
//!   `PUT .../eventbus/processconfiguration/set-secret`; once the `POST`
//!   succeeded the item exists, so a failed `set-secret` reports the
//!   identifier and the credentials are retried by the next apply.
//! - **Update**: `PUT` sends name, description, tags and settings
//!   together; every attribute changes in place. Changed credentials are
//!   sent with `set-secret`.
//! - **Delete**: `DELETE`; an already deleted item counts as deleted.
//! - **Uncertain create**: names are not unique, so the provider adopts an
//!   item only when exactly one item of the class matches the request.
//! - Credentials are write-only: the API never returns them, and Carina
//!   compares them against what it sent last. Removing one from the
//!   configuration leaves it set in SAKURA Cloud (there is no way to
//!   unset it).
//! - Icons are not managed (requests send none).

use crate::SakuraProvider;
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::eventbus::types::{
    CommonServiceItem, CreateCommonServiceItemRequest, ScheduleSettingsStartsAt, SetSecretRequest,
    Settings, TriggerSettingsConditionsItem, UpdateCommonServiceItemRequest,
};
use crate::eventbus::{list_items, update_item};
use crate::schema::{EVENTBUS_PROCESS_CONFIGURATION, EVENTBUS_SCHEDULE, EVENTBUS_TRIGGER};
use crate::transport::Transport;
use carina_plugin_sdk::protocol::types::Observation;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;

/// `ProcessConfigurationSettings.Destination` values.
pub(crate) const DESTINATIONS: [&str; 3] = ["simplenotification", "simplemq", "autoscale"];
/// `ScheduleSettings.RecurringUnit` values.
pub(crate) const RECURRING_UNITS: [&str; 3] = ["min", "hour", "day"];
/// Trigger condition operators.
pub(crate) const CONDITION_OPS: [&str; 2] = ["eq", "in"];

/// Write-only credentials of a process configuration.
pub(crate) const SIMPLEMQ_API_KEY: &str = "simplemq_api_key";
pub(crate) const SAKURA_ACCESS_TOKEN: &str = "sakura_access_token";
pub(crate) const SAKURA_ACCESS_TOKEN_SECRET: &str = "sakura_access_token_secret";
const CREDENTIALS: [&str; 3] = [
    SIMPLEMQ_API_KEY,
    SAKURA_ACCESS_TOKEN,
    SAKURA_ACCESS_TOKEN_SECRET,
];

/// Attributes every kind updates with `PUT`.
const COMMON: [&str; 3] = ["name", "description", "tags"];

/// Which EventBus resource a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    ProcessConfiguration,
    Schedule,
    Trigger,
}

impl Kind {
    pub(crate) fn of(resource_type: &str) -> Option<Self> {
        match resource_type {
            EVENTBUS_PROCESS_CONFIGURATION => Some(Self::ProcessConfiguration),
            EVENTBUS_SCHEDULE => Some(Self::Schedule),
            EVENTBUS_TRIGGER => Some(Self::Trigger),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::ProcessConfiguration => EVENTBUS_PROCESS_CONFIGURATION,
            Self::Schedule => EVENTBUS_SCHEDULE,
            Self::Trigger => EVENTBUS_TRIGGER,
        }
    }

    /// `Provider.Class`.
    fn class(self) -> &'static str {
        match self {
            Self::ProcessConfiguration => "eventbusprocessconfiguration",
            Self::Schedule => "eventbusschedule",
            Self::Trigger => "eventbustrigger",
        }
    }

    /// The attribute that holds the resource ID.
    fn id_attribute(self) -> &'static str {
        match self {
            Self::ProcessConfiguration => "process_configuration_id",
            Self::Schedule => "schedule_id",
            Self::Trigger => "trigger_id",
        }
    }

    /// Class-specific attributes sent in `Settings`.
    fn settings_attributes(self) -> &'static [&'static str] {
        match self {
            Self::ProcessConfiguration => &["destination", "parameters"],
            Self::Schedule => &[
                "process_configuration_id",
                "starts_at",
                "crontab",
                "recurring_step",
                "recurring_unit",
            ],
            Self::Trigger => &["process_configuration_id", "source", "types", "conditions"],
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

fn one_of(key: &str, value: &str, allowed: &[&str]) -> Result<(), ProviderError> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(invalid(format!(
            "{key} must be one of {}, got {value:?}",
            allowed.join(", ")
        )))
    }
}

/// `^(?!data$)[a-z0-9]{1,20}$`, the condition key pattern.
fn valid_condition_key(key: &str) -> bool {
    key != "data"
        && (1..=20).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn settings(kind: Kind, attrs: &Attrs) -> Result<Json, ProviderError> {
    match kind {
        Kind::ProcessConfiguration => {
            let destination = attrs.required_string("destination")?;
            one_of("destination", &destination, &DESTINATIONS)?;
            let parameters = attrs.object("parameters")?.unwrap_or_default();
            Ok(json!({
                "Destination": destination,
                // The API takes the parameters as a JSON string.
                "Parameters": Json::Object(parameters).to_string(),
            }))
        }
        Kind::Schedule => {
            let mut settings = Map::new();
            settings.insert(
                "ProcessConfigurationID".into(),
                json!(attrs.required_string("process_configuration_id")?),
            );
            let starts_at = attrs
                .int("starts_at")?
                .ok_or_else(|| invalid("starts_at is required"))?;
            settings.insert("StartsAt".into(), json!(starts_at));
            let crontab = attrs.string("crontab")?.filter(|c| !c.is_empty());
            let step = attrs.int("recurring_step")?;
            let unit = attrs.string("recurring_unit")?;
            match (crontab, step, unit) {
                (Some(crontab), None, None) => {
                    settings.insert("Crontab".into(), json!(crontab));
                }
                (None, Some(step), Some(unit)) if step > 0 => {
                    one_of("recurring_unit", &unit, &RECURRING_UNITS)?;
                    settings.insert("RecurringStep".into(), json!(step));
                    settings.insert("RecurringUnit".into(), json!(unit));
                }
                _ => {
                    return Err(invalid(
                        "set either crontab, or a positive recurring_step with recurring_unit",
                    ));
                }
            }
            Ok(Json::Object(settings))
        }
        Kind::Trigger => {
            let mut settings = Map::new();
            settings.insert(
                "ProcessConfigurationID".into(),
                json!(attrs.required_string("process_configuration_id")?),
            );
            settings.insert("Source".into(), json!(attrs.required_string("source")?));
            if let Some(types) = attrs.string_list("types")?.filter(|t| !t.is_empty()) {
                settings.insert("Types".into(), json!(types));
            }
            let mut conditions = Vec::new();
            for condition in attrs.object_list("conditions")?.unwrap_or_default() {
                let key = condition.required_string("key")?;
                if !valid_condition_key(&key) {
                    return Err(invalid(format!(
                        "condition keys are 1 to 20 lowercase letters and digits, and not \
                         \"data\"; got {key:?}"
                    )));
                }
                let op = condition.required_string("op")?;
                one_of("op", &op, &CONDITION_OPS)?;
                let values = condition.string_list("values")?.unwrap_or_default();
                match (op.as_str(), values.len()) {
                    ("eq", 1) => {}
                    ("eq", _) => return Err(invalid("an eq condition takes exactly one value")),
                    (_, 0) => return Err(invalid("an in condition takes at least one value")),
                    _ => {}
                }
                conditions.push(json!({ "Key": key, "Op": op, "Values": values }));
            }
            if !conditions.is_empty() {
                settings.insert("Conditions".into(), Json::Array(conditions));
            }
            Ok(Json::Object(settings))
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

fn create_request(
    kind: Kind,
    desired: &Desired,
) -> Result<CreateCommonServiceItemRequest, ProviderError> {
    request(
        kind.resource_type(),
        json!({ "CommonServiceItem": {
            "Name": desired.name,
            "Description": desired.description,
            "Tags": desired.tags,
            "Provider": { "Class": kind.class() },
            "Settings": desired.settings,
        }}),
    )
}

/// The `PUT` body, checked against the spec. Sent as JSON so that empty
/// tags clear the tags (see [`update_item`]).
fn update_body(kind: Kind, desired: &Desired) -> Result<Json, ProviderError> {
    let body = json!({ "CommonServiceItem": {
        "Name": desired.name,
        // An empty description clears it.
        "Description": desired.description.clone().unwrap_or_default(),
        "Tags": desired.tags,
        "Settings": desired.settings,
    }});
    let _: UpdateCommonServiceItemRequest = request(kind.resource_type(), body.clone())?;
    Ok(body)
}

/// The `set-secret` body for the destination, or `None` when the
/// configuration holds no credentials. `value` looks a credential up.
fn secret_request(
    destination: &str,
    value: impl Fn(&str) -> Result<Option<String>, ProviderError>,
) -> Result<Option<SetSecretRequest>, ProviderError> {
    let api_key = value(SIMPLEMQ_API_KEY)?;
    let token = value(SAKURA_ACCESS_TOKEN)?;
    let token_secret = value(SAKURA_ACCESS_TOKEN_SECRET)?;
    let secret = match destination {
        "simplemq" => {
            if token.is_some() || token_secret.is_some() {
                return Err(invalid(format!(
                    "the simplemq destination takes {SIMPLEMQ_API_KEY}, not \
                     {SAKURA_ACCESS_TOKEN} / {SAKURA_ACCESS_TOKEN_SECRET}"
                )));
            }
            api_key.map(|key| json!({ "APIKey": key }))
        }
        _ => {
            if api_key.is_some() {
                return Err(invalid(format!(
                    "the {destination} destination takes {SAKURA_ACCESS_TOKEN} and \
                     {SAKURA_ACCESS_TOKEN_SECRET}, not {SIMPLEMQ_API_KEY}"
                )));
            }
            match (token, token_secret) {
                (Some(token), Some(secret)) => Some(json!({
                    "AccessToken": token,
                    "AccessTokenSecret": secret,
                })),
                (None, None) => None,
                _ => {
                    return Err(invalid(format!(
                        "set {SAKURA_ACCESS_TOKEN} and {SAKURA_ACCESS_TOKEN_SECRET} together"
                    )));
                }
            }
        }
    };
    secret
        .map(|secret| request(EVENTBUS_PROCESS_CONFIGURATION, json!({ "Secret": secret })))
        .transpose()
}

fn non_empty_string(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::String(value)) if !value.is_empty() => Some(value.clone()),
        _ => None,
    }
}

/// Observed attributes of an item. Credentials are never returned.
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
    if let Some(description) = item.description.clone().filter(|d| !d.is_empty()) {
        map.insert("description".into(), Value::String(description));
    }
    if !item.tags.is_empty() {
        map.insert("tags".into(), Value::StringList(item.tags.clone()));
    }
    match (kind, &item.settings) {
        (Kind::ProcessConfiguration, Settings::ProcessConfigurationSettings(settings)) => {
            map.insert(
                "destination".into(),
                Value::String(settings.destination.to_string()),
            );
            // Only a JSON object can be observed as the `parameters` map;
            // anything else (edited outside Carina) shows up as drift.
            if let Ok(object @ Json::Object(_)) = serde_json::from_str(&settings.parameters)
                && let Ok(value) = serde_json::from_value::<Value>(object)
            {
                map.insert("parameters".into(), value);
            }
        }
        (Kind::Schedule, Settings::ScheduleSettings(settings)) => {
            map.insert(
                "process_configuration_id".into(),
                Value::String(settings.process_configuration_id.clone()),
            );
            // Requests send an integer; responses return a string.
            let starts_at = match &settings.starts_at {
                ScheduleSettingsStartsAt::Int64(value) => Some(*value),
                ScheduleSettingsStartsAt::String(value) => value.parse().ok(),
            };
            if let Some(starts_at) = starts_at {
                map.insert("starts_at".into(), Value::Int(starts_at));
            }
            if let Some(crontab) = settings.crontab.clone().filter(|c| !c.is_empty()) {
                map.insert("crontab".into(), Value::String(crontab));
            }
            if let (Some(step), Some(unit)) = (settings.recurring_step, settings.recurring_unit) {
                map.insert("recurring_step".into(), Value::Int(step));
                map.insert("recurring_unit".into(), Value::String(unit.to_string()));
            }
        }
        (Kind::Trigger, Settings::TriggerSettings(settings)) => {
            map.insert(
                "process_configuration_id".into(),
                Value::String(settings.process_configuration_id.clone()),
            );
            map.insert("source".into(), Value::String(settings.source.clone()));
            if let Some(types) = settings.types.clone().filter(|t| !t.is_empty()) {
                map.insert("types".into(), Value::StringList(types));
            }
            let conditions: Vec<Value> = settings
                .conditions
                .iter()
                .flatten()
                .map(|condition| {
                    let (key, op, values) = match condition {
                        TriggerSettingsConditionsItem::Eq(c) => {
                            (c.key.to_string(), "eq", c.values.to_vec())
                        }
                        TriggerSettingsConditionsItem::In(c) => {
                            (c.key.to_string(), "in", c.values.clone())
                        }
                    };
                    Value::Map(BTreeMap::from([
                        ("key".into(), Value::String(key)),
                        ("op".into(), Value::String(op.into())),
                        ("values".into(), Value::StringList(values)),
                    ]))
                })
                .collect();
            if !conditions.is_empty() {
                map.insert("conditions".into(), Value::List(conditions));
            }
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

/// Settings in a form where a request and a response compare equal:
/// `StartsAt` as a number, `Parameters` parsed, and empty optional lists
/// dropped.
fn comparable_settings(settings: &Json) -> Json {
    let mut settings = settings.clone();
    if let Json::Object(map) = &mut settings {
        if let Some(Json::String(starts_at)) = map.get("StartsAt")
            && let Ok(number) = starts_at.parse::<i64>()
        {
            map.insert("StartsAt".into(), json!(number));
        }
        if let Some(Json::String(parameters)) = map.get("Parameters")
            && let Ok(parsed) = serde_json::from_str::<Json>(parameters)
        {
            map.insert("Parameters".into(), parsed);
        }
        map.retain(|_, value| {
            !value.is_null() && value != &Json::Array(Vec::new()) && value != &json!("")
        });
    }
    settings
}

fn matches(item: &CommonServiceItem, desired: &Desired) -> bool {
    item.name == desired.name
        && non_empty_string(item.description.as_ref().map(|d| json!(d)).as_ref())
            == desired.description
        && item.tags == desired.tags
        && serde_json::to_value(&item.settings).is_ok_and(|settings| {
            comparable_settings(&settings) == comparable_settings(&desired.settings)
        })
}

fn find_created<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    desired: &Desired,
) -> Option<CommonServiceItem> {
    let list = list_items(
        &provider.transport,
        &provider.eventbus_endpoint,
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

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    match provider
        .eventbus()
        .read_common_service_item(&identifier.as_str().to_string())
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

fn desired_attribute(attrs: &Attrs, key: &str) -> Result<Option<String>, ProviderError> {
    Ok(attrs.string(key)?.filter(|value| !value.is_empty()))
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let built = Attrs::desired(&request_.resource.attributes).and_then(|attrs| {
        let desired = desired(kind, &attrs)?;
        let secret = match kind {
            Kind::ProcessConfiguration => {
                let destination = attrs.required_string("destination")?;
                secret_request(&destination, |key| desired_attribute(&attrs, key))?
            }
            _ => None,
        };
        Ok((create_request(kind, &desired)?, desired, secret))
    });
    let (body, desired, secret) = match built {
        Ok(built) => built,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let client = provider.eventbus();
    let item = match client.create_common_service_item(&body) {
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
    let observed = attributes(kind, &item);
    let Some(secret) = secret else {
        let issued = attempt.issued(identifier, Sent::AllRequestAttributes);
        return match observed {
            Ok(attributes) => Ok(issued.succeeded(attributes)),
            Err(error) => {
                Err(issued.identifier_reported(Observation::ReadFailed(error.clone()), error))
            }
        };
    };
    // The item exists from here on; the credentials need a second request.
    let sent: Vec<&str> = COMMON
        .iter()
        .chain(kind.settings_attributes())
        .copied()
        .collect();
    let issued = attempt.issued(identifier, Sent::only(sent));
    match client.set_process_configuration_secret(&item.id, &secret) {
        Ok(_) => match observed {
            Ok(attributes) => Ok(issued.succeeded(attributes)),
            Err(error) => {
                Err(issued.identifier_reported(Observation::ReadFailed(error.clone()), error))
            }
        },
        Err(error) => {
            let observation = match read(provider, kind, id, issued.identifier()) {
                Ok(outcome) => Observation::Read(outcome),
                Err(error) => Observation::ReadFailed(error),
            };
            Err(issued
                .identifier_reported(observation, provider_error(kind.resource_type(), &error)))
        }
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request_: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    let credentials: &[&str] = match kind {
        Kind::ProcessConfiguration => &CREDENTIALS,
        _ => &[],
    };
    let mut put = false;
    let mut changed_credentials = BTreeMap::new();
    for op in &request_.patch.ops {
        let key = op.key();
        if credentials.contains(&key) {
            // Removing a credential cannot unset it in SAKURA Cloud.
            match op.sent_value() {
                Some(Value::String(value)) if !value.is_empty() => {
                    changed_credentials.insert(key.to_string(), value.clone());
                }
                Some(_) => return Err(invalid(format!("{key} must be a non-empty string"))),
                None => {}
            }
        } else if COMMON.contains(&key) || kind.settings_attributes().contains(&key) {
            put = true;
        } else {
            return Err(invalid(format!(
                "{key} cannot be updated in place on {}",
                kind.resource_type()
            )));
        }
    }
    let state = request_.state_after_patch();
    let attrs = Attrs::persisted(&state.attributes)?;
    let desired = desired(kind, &attrs)?;
    // Check the credentials before the first request.
    let secret = if changed_credentials.is_empty() {
        None
    } else {
        let destination = attrs.required_string("destination")?;
        let secret = secret_request(&destination, |key| {
            Ok(changed_credentials.get(key).cloned())
        })?;
        if secret.is_none() {
            return Err(invalid("no credentials to send"));
        }
        secret
    };
    let client = provider.eventbus();
    let mut item = None;
    if put {
        let response = update_item(
            &provider.transport,
            &provider.eventbus_endpoint,
            identifier.as_str(),
            &update_body(kind, &desired)?,
        )
        .map_err(|error| provider_error(kind.resource_type(), &error))?;
        item = Some(response.common_service_item);
    }
    if let Some(secret) = secret {
        client
            .set_process_configuration_secret(&identifier.as_str().to_string(), &secret)
            .map_err(|error| provider_error(kind.resource_type(), &error))?;
    }
    let item = match item {
        Some(item) => item,
        None => {
            client
                .read_common_service_item(&identifier.as_str().to_string())
                .map_err(|error| provider_error(kind.resource_type(), &error))?
                .common_service_item
        }
    };
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: persisted(attributes(kind, &item)?),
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
        .eventbus()
        .delete_common_service_item(&identifier.as_str().to_string())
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

    fn assert_invalid<T: std::fmt::Debug>(result: Result<T, ProviderError>) {
        let error = result.unwrap_err();
        assert!(
            format!("{error:?}").starts_with("InvalidInput("),
            "{error:?}"
        );
    }

    #[test]
    fn process_configuration_parameters_are_a_json_string() {
        let desired = desired(
            Kind::ProcessConfiguration,
            &attrs(json!({
                "name": "notify",
                "destination": "simplenotification",
                "parameters": {"group_id": "123456789012", "message": "hi"},
            })),
        )
        .unwrap();
        let parameters = desired.settings["Parameters"].as_str().unwrap();
        assert_eq!(
            serde_json::from_str::<Json>(parameters).unwrap(),
            json!({"group_id": "123456789012", "message": "hi"})
        );
        create_request(Kind::ProcessConfiguration, &desired).unwrap();
        let body = update_body(Kind::ProcessConfiguration, &desired).unwrap();
        // Empty tags are sent, so that removing the last tag clears it.
        assert_eq!(body["CommonServiceItem"]["Tags"], json!([]));
        assert_eq!(body["CommonServiceItem"]["Description"], "");
    }

    #[test]
    fn credentials_match_the_destination() {
        let creds = |pairs: &[(&str, &str)]| {
            let map: BTreeMap<String, String> = pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            move |key: &str| Ok(map.get(key).cloned())
        };
        assert!(
            secret_request("simplemq", creds(&[(SIMPLEMQ_API_KEY, "k")]))
                .unwrap()
                .is_some()
        );
        assert_invalid(secret_request(
            "simplemq",
            creds(&[(SAKURA_ACCESS_TOKEN, "t")]),
        ));
        assert_invalid(secret_request(
            "simplenotification",
            creds(&[(SAKURA_ACCESS_TOKEN, "t")]),
        ));
        assert!(
            secret_request(
                "autoscale",
                creds(&[
                    (SAKURA_ACCESS_TOKEN, "t"),
                    (SAKURA_ACCESS_TOKEN_SECRET, "s")
                ])
            )
            .unwrap()
            .is_some()
        );
        assert!(secret_request("autoscale", creds(&[])).unwrap().is_none());
    }

    #[test]
    fn schedules_take_crontab_or_recurrence() {
        let base =
            json!({"name": "s", "process_configuration_id": "1", "starts_at": 1700000000000_i64});
        let with = |extra: Json| {
            let mut value = base.clone();
            value
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            desired(Kind::Schedule, &attrs(value))
        };
        let cron = with(json!({"crontab": "*/15 * * * *"})).unwrap();
        assert_eq!(cron.settings["Crontab"], "*/15 * * * *");
        create_request(Kind::Schedule, &cron).unwrap();
        let recurring = with(json!({"recurring_step": 1, "recurring_unit": "day"})).unwrap();
        create_request(Kind::Schedule, &recurring).unwrap();
        assert_invalid(with(json!({})));
        assert_invalid(with(
            json!({"crontab": "* * * * *", "recurring_step": 1, "recurring_unit": "day"}),
        ));
        assert_invalid(with(json!({"recurring_step": 1, "recurring_unit": "week"})));
    }

    #[test]
    fn trigger_conditions_follow_the_spec() {
        let trigger = |conditions: Json| {
            desired(
                Kind::Trigger,
                &attrs(json!({
                    "name": "t",
                    "process_configuration_id": "1",
                    "source": "s",
                    "conditions": conditions,
                })),
            )
        };
        let ok = trigger(json!([
            {"key": "region", "op": "in", "values": ["a", "b"]},
            {"key": "zone", "op": "eq", "values": ["c"]},
        ]))
        .unwrap();
        create_request(Kind::Trigger, &ok).unwrap();
        assert_invalid(trigger(
            json!([{"key": "zone", "op": "eq", "values": ["a", "b"]}]),
        ));
        assert_invalid(trigger(
            json!([{"key": "data", "op": "eq", "values": ["a"]}]),
        ));
        assert_invalid(trigger(
            json!([{"key": "Zone", "op": "eq", "values": ["a"]}]),
        ));
        assert_invalid(trigger(
            json!([{"key": "zone", "op": "ne", "values": ["a"]}]),
        ));
    }

    #[test]
    fn responses_compare_with_requests() {
        assert_eq!(
            comparable_settings(&json!({"StartsAt": "1700000000000", "Types": null})),
            comparable_settings(&json!({"StartsAt": 1700000000000_i64}))
        );
        assert_eq!(
            comparable_settings(&json!({"Parameters": "{\"a\": 1}"})),
            comparable_settings(&json!({"Parameters": "{\"a\":1}"}))
        );
    }
}
