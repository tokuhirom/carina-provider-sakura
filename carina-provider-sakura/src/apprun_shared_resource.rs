//! AppRun (shared) resource: `sakura.apprun_shared.Application`.
//!
//! Lifecycle:
//!
//! - **Identifier**: the application ID.
//! - **Create**: makes sure the project's AppRun user exists (as the
//!   Terraform provider does), creates the application, then sets the
//!   packet filter when one is configured.
//! - **Update**: `PATCH` with the whole desired configuration and
//!   `all_traffic_available`, so the new version takes all the traffic;
//!   the packet filter has its own `PATCH`. `name` is create-only.
//! - **Write-only values**: registry passwords and secret values are never
//!   read back. Carina re-sends them with every update (`Reassert`); if an
//!   update arrives without `components`, the provider asks the API to keep
//!   the stored values (`action: keep`, secret values left out).
//! - **Uncertain create**: adopted when exactly one application has the
//!   requested name (names are unique: a duplicate is a 409).
//! - **Delete**: `DELETE`; a missing application counts as deleted.

use crate::SakuraProvider;
use crate::apprun_shared::types::{
    CreateApplicationBody, HandlerReadApplication, PatchApplicationBody, PatchPacketFilterBody,
};
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::openapi_runtime::ApiError;
use crate::schema::APPRUN_SHARED_APPLICATION;
use crate::transport::Transport;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;

const APPLICATION_KEYS: &[&str] = &[
    "port",
    "timeout_seconds",
    "min_scale",
    "max_scale",
    "scale_target_concurrency",
    "components",
];
const PACKET_FILTER: &str = "packet_filter";

fn error(error: &ApiError) -> ProviderError {
    provider_error(APPRUN_SHARED_APPLICATION, error)
}

fn uuid(identifier: &AppliedIdentifier) -> Result<uuid::Uuid, ProviderError> {
    uuid::Uuid::parse_str(identifier.as_str()).map_err(|_| {
        invalid(format!(
            "{:?} is not an application ID",
            identifier.as_str()
        ))
    })
}

/// JSON from the API as a Carina value; nulls are left out of maps.
fn value(json: &Json) -> Option<Value> {
    Some(match json {
        Json::Null => return None,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Int(n.as_i64()?),
        Json::String(s) => Value::String(s.clone()),
        Json::Array(items) => Value::List(items.iter().filter_map(value).collect()),
        Json::Object(map) => Value::Map(
            map.iter()
                .filter_map(|(k, v)| value(v).map(|v| (k.clone(), v)))
                .collect(),
        ),
    })
}

/// A copy of `json` without nulls, so optional fields stay unset.
fn strip_nulls(json: &Json) -> Json {
    match json {
        Json::Object(map) => Json::Object(
            map.iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k.clone(), strip_nulls(v)))
                .collect(),
        ),
        Json::Array(items) => Json::Array(items.iter().map(strip_nulls).collect()),
        other => other.clone(),
    }
}

/// `components` as observed: what the API returns, minus empty lists, so
/// that an unset `env` or `secret` reads back unset.
fn observed_components(components: &Json) -> Option<Value> {
    let mut components = strip_nulls(components);
    if let Json::Array(items) = &mut components {
        for item in items.iter_mut() {
            if let Json::Object(map) = item {
                for key in ["env", "secret"] {
                    if map
                        .get(key)
                        .and_then(Json::as_array)
                        .is_some_and(Vec::is_empty)
                    {
                        map.remove(key);
                    }
                }
                // The API answers `{}` for a component without a probe.
                if map
                    .get("probe")
                    .and_then(Json::as_object)
                    .is_some_and(|probe| probe.get("http_get").is_none_or(Json::is_null))
                {
                    map.remove("probe");
                }
            }
        }
    }
    value(&components)
}

fn attributes(
    app: &HandlerReadApplication,
    packet_filter: Option<Value>,
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let json = serde_json::to_value(app)
        .map_err(|e| invalid(format!("cannot read the application: {e}")))?;
    let mut map = BTreeMap::new();
    for key in [
        "name",
        "port",
        "timeout_seconds",
        "min_scale",
        "max_scale",
        "scale_target_concurrency",
        "public_url",
        "status",
        "resource_id",
        "created_at",
    ] {
        if let Some(v) = json.get(key).and_then(value) {
            map.insert(key.to_string(), v);
        }
    }
    map.insert("application_id".into(), Value::String(app.id.clone()));
    if let Some(components) = json.get("components").and_then(observed_components) {
        map.insert("components".into(), components);
    }
    if let Some(filter) = packet_filter {
        map.insert(PACKET_FILTER.into(), filter);
    }
    Ok(map)
}

/// The packet filter as observed, or `None` when it is off with no
/// sources (the API's default, which an unset `packet_filter` means).
fn observed_packet_filter<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &uuid::Uuid,
) -> Result<Option<Value>, ApiError> {
    let filter = provider
        .apprun_shared()
        .read_application_packet_filter(id)?;
    if !filter.is_enabled && filter.settings.is_empty() {
        return Ok(None);
    }
    let mut map = BTreeMap::from([("enabled".to_string(), Value::Bool(filter.is_enabled))]);
    if !filter.settings.is_empty() {
        map.insert(
            "settings".into(),
            Value::List(
                filter
                    .settings
                    .iter()
                    .map(|s| {
                        Value::Map(BTreeMap::from([
                            ("from_ip".to_string(), Value::String(s.from_ip.clone())),
                            (
                                "from_ip_prefix_length".to_string(),
                                Value::Int(s.from_ip_prefix_length),
                            ),
                        ]))
                    })
                    .collect(),
            ),
        );
    }
    Ok(Some(Value::Map(map)))
}

fn observe<T: Transport>(
    provider: &SakuraProvider<T>,
    identifier: &AppliedIdentifier,
) -> Result<Option<BTreeMap<String, Value>>, ProviderError> {
    let id = uuid(identifier)?;
    let app = match provider.apprun_shared().read_application(&id.to_string()) {
        Ok(app) => app,
        Err(e) if e.is_not_found() => return Ok(None),
        Err(e) => return Err(error(&e)),
    };
    let filter = match observed_packet_filter(provider, &id) {
        Ok(filter) => filter,
        Err(e) if e.is_not_found() => return Ok(None),
        Err(e) => return Err(error(&e)),
    };
    attributes(&app, filter).map(Some)
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    Ok(match observe(provider, identifier)? {
        Some(attributes) => ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes,
            },
        },
        None => ReadOutcome::NotFound { id: id.clone() },
    })
}

/// The `components` request JSON. `sent` holds the values Carina sent
/// (write-only values in plain text); without it, the stored write-only
/// values are kept.
fn components_request(components: &Json, sent: bool, patch: bool) -> Result<Json, ProviderError> {
    let Json::Array(items) = strip_nulls(components) else {
        return Err(invalid("components must be a list of blocks"));
    };
    if items.is_empty() {
        return Err(invalid("components must have at least one component"));
    }
    let mut out = Vec::new();
    for item in items {
        let Json::Object(mut component) = item else {
            return Err(invalid("components must be a list of blocks"));
        };
        if let Some(Json::Object(source)) = component.get_mut("deploy_source")
            && let Some(Json::Object(registry)) = source.get_mut("container_registry")
        {
            if !sent {
                registry.remove("password");
            }
            if patch {
                let action = if sent { "new" } else { "keep" };
                registry.insert("action".into(), json!(action));
            }
        }
        if !sent && let Some(Json::Array(secrets)) = component.get_mut("secret") {
            for secret in secrets.iter_mut() {
                if let Json::Object(secret) = secret {
                    secret.remove("value");
                }
            }
        }
        out.push(Json::Object(component));
    }
    Ok(Json::Array(out))
}

fn application_body(attrs: &Attrs, components: Json) -> Result<Map<String, Json>, ProviderError> {
    let mut body = Map::new();
    if let Some(port) = attrs.int("port")? {
        body.insert("port".into(), json!(port));
    }
    // The schema defaults, for callers that leave them out.
    for (key, default) in [
        ("timeout_seconds", 60),
        ("min_scale", 0),
        ("max_scale", 10),
        ("scale_target_concurrency", 100),
    ] {
        body.insert(key.into(), json!(attrs.int(key)?.unwrap_or(default)));
    }
    body.insert("components".into(), components);
    Ok(body)
}

/// The packet filter request: the configured one, or off with no sources
/// when `packet_filter` is unset.
fn packet_filter_body(attrs: &Attrs) -> Result<PatchPacketFilterBody, ProviderError> {
    let body = match attrs.block(PACKET_FILTER)? {
        None => json!({ "is_enabled": false, "settings": [] }),
        Some(filter) => {
            let settings = filter
                .json("settings")
                .map(strip_nulls)
                .unwrap_or(json!([]));
            json!({ "is_enabled": filter.bool_or("enabled", false)?, "settings": settings })
        }
    };
    request(APPRUN_SHARED_APPLICATION, body)
}

fn find_by_name<T: Transport>(
    provider: &SakuraProvider<T>,
    name: &str,
) -> Result<Option<AppliedIdentifier>, ProviderError> {
    // A project holds at most 20 applications, so one page of 100 has
    // them all.
    let page_size = std::num::NonZeroU64::new(100).expect("non-zero");
    let list = provider
        .apprun_shared()
        .list_applications(None, Some(&page_size), None, None)
        .map_err(|e| error(&e))?;
    let mut matches = list.data.iter().filter(|app| app.name == name);
    match (matches.next(), matches.next()) {
        (Some(app), None) => AppliedIdentifier::new(app.id.clone())
            .map(Some)
            .map_err(|_| invalid("empty application ID")),
        _ => Ok(None),
    }
}

fn ensure_user<T: Transport>(provider: &SakuraProvider<T>) -> Result<(), ProviderError> {
    match provider.apprun_shared().read_user() {
        Ok(_) => Ok(()),
        Err(e) if e.is_not_found() => match provider.apprun_shared().create_user() {
            Ok(_) => Ok(()),
            Err(e) if e.status().is_some_and(|s| s.as_u16() == 409) => Ok(()),
            Err(e) => Err(error(&e)),
        },
        Err(e) => Err(error(&e)),
    }
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<Never>, CreateVerdict<Never>> {
    let built = (|| {
        let attrs = Attrs::desired(&request_.resource.attributes)?;
        let name = attrs.required_string("name")?;
        let components = attrs
            .json("components")
            .ok_or_else(|| invalid("components is required"))?;
        let mut body = application_body(&attrs, components_request(components, true, false)?)?;
        body.insert("name".into(), json!(name));
        let body: CreateApplicationBody = request(APPRUN_SHARED_APPLICATION, Json::Object(body))?;
        let filter = packet_filter_body(&attrs)?;
        let has_filter = attrs.contains(PACKET_FILTER);
        Ok((name, body, filter, has_filter))
    })();
    let (name, body, filter, has_filter) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    if let Err(e) = ensure_user(provider) {
        return Err(attempt.not_created(e));
    }
    let created = match provider.apprun_shared().create_application(&body) {
        Ok(created) => created,
        Err(e) if e.outcome_unknown() => {
            return match find_by_name(provider, &name) {
                Ok(Some(identifier)) => {
                    let issued = attempt.issued(identifier, Sent::AllRequestAttributes);
                    let observation = match read(provider, id, issued.identifier()) {
                        Ok(outcome) => Observation::Read(outcome),
                        Err(error) => Observation::ReadFailed(error),
                    };
                    Err(issued.identifier_reported(observation, error(&e)))
                }
                _ => Err(attempt.not_created(
                    ProviderError::api_error(format!(
                        "the create request may have reached SAKURA Cloud ({e}); check for \
                         application {name:?} before retrying"
                    ))
                    .for_provider(crate::PROVIDER_NAME),
                )),
            };
        }
        Err(e) => return Err(attempt.not_created(error(&e))),
    };
    let identifier = match AppliedIdentifier::new(created.id.clone()) {
        Ok(identifier) => identifier,
        Err(_) => return Err(attempt.not_created(invalid("empty application ID"))),
    };
    let issued = attempt.issued(identifier, Sent::AllRequestAttributes);
    let finish = (|| {
        let id = uuid(issued.identifier())?;
        if has_filter {
            provider
                .apprun_shared()
                .patch_application_packet_filter(&id, &filter)
                .map_err(|e| error(&e))?;
        }
        observe(provider, issued.identifier())?
            .ok_or_else(|| invalid("the application disappeared after create"))
    })();
    match finish {
        Ok(attributes) => Ok(issued.succeeded(attributes)),
        Err(e) => {
            let observation = match read(provider, id, issued.identifier()) {
                Ok(outcome) => Observation::Read(outcome),
                Err(error) => Observation::ReadFailed(error),
            };
            Err(issued.identifier_reported(observation, e))
        }
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request_: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    let mut allowed = APPLICATION_KEYS.to_vec();
    allowed.push(PACKET_FILTER);
    crate::attrs::check_patch_keys(APPRUN_SHARED_APPLICATION, &request_, &allowed)?;
    let app_id = uuid(identifier)?;
    let sent_components = request_
        .patch
        .ops
        .iter()
        .find(|op| op.key() == "components")
        .and_then(|op| op.sent_value())
        .map(serde_json::to_value)
        .transpose()
        .map_err(|e| invalid(format!("components are not representable: {e}")))?;
    let app_changed = request_
        .patch
        .ops
        .iter()
        .any(|op| APPLICATION_KEYS.contains(&op.key()));
    let filter_changed = request_
        .patch
        .ops
        .iter()
        .any(|op| op.key() == PACKET_FILTER);
    let state = request_.state_after_patch();
    let attrs = Attrs::persisted(&state.attributes)?;
    // Check every request before the first call.
    let app_body: Option<PatchApplicationBody> = if app_changed {
        let components = match &sent_components {
            Some(sent) => components_request(sent, true, true)?,
            None => components_request(
                attrs
                    .json("components")
                    .ok_or_else(|| invalid("components is required"))?,
                false,
                true,
            )?,
        };
        let mut body = application_body(&attrs, components)?;
        body.insert("all_traffic_available".into(), json!(true));
        Some(request(APPRUN_SHARED_APPLICATION, Json::Object(body))?)
    } else {
        None
    };
    let filter_body = if filter_changed {
        Some(packet_filter_body(&attrs)?)
    } else {
        None
    };
    if let Some(body) = app_body {
        provider
            .apprun_shared()
            .patch_application(&app_id.to_string(), &body)
            .map_err(|e| error(&e))?;
    }
    if let Some(body) = filter_body {
        provider
            .apprun_shared()
            .patch_application_packet_filter(&app_id, &body)
            .map_err(|e| error(&e))?;
    }
    let attributes = observe(provider, identifier)?.ok_or_else(|| {
        invalid(format!(
            "application {} no longer exists",
            identifier.as_str()
        ))
    })?;
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: persisted(attributes),
            },
        },
    ))
}

pub(crate) fn delete<T: Transport>(
    provider: &SakuraProvider<T>,
    identifier: &AppliedIdentifier,
) -> Result<DeleteOutcome<Never>, ProviderError> {
    let id = uuid(identifier)?;
    match provider.apprun_shared().delete_application(&id.to_string()) {
        Ok(()) => Ok(DeleteOutcome::Deleted),
        Err(e) if e.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(e) => Err(error(&e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_only_values_are_kept_when_not_sent() {
        let components = json!([{
            "name": "web",
            "max_cpu": "0.5",
            "max_memory": "1Gi",
            "deploy_source": { "container_registry": {
                "image": "ghcr.io/o/a:1", "username": "u", "password": "hash", "server": null
            }},
            "secret": [{ "key": "TOKEN", "value": "hash" }]
        }]);
        let kept = components_request(&components, false, true).unwrap();
        let registry = &kept[0]["deploy_source"]["container_registry"];
        assert_eq!(registry["action"], "keep");
        assert!(registry.get("password").is_none());
        assert!(registry.get("server").is_none());
        assert!(kept[0]["secret"][0].get("value").is_none());

        let sent = components_request(&components, true, true).unwrap();
        assert_eq!(
            sent[0]["deploy_source"]["container_registry"]["action"],
            "new"
        );
        assert_eq!(sent[0]["secret"][0]["value"], "hash");

        let created = components_request(&components, true, false).unwrap();
        assert!(
            created[0]["deploy_source"]["container_registry"]
                .get("action")
                .is_none()
        );
        assert!(components_request(&json!([]), true, false).is_err());
    }
}
