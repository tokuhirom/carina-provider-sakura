//! Monitoring Suite alerts: `sakura.monitoring_suite.AlertProject`,
//! `.AlertRule`, `.AlertLogMeasureRule`, `.AlertNotificationTarget` and
//! `.AlertNotificationRouting`, and `sakura.monitoring_suite.Dashboard`
//! (a dashboard project, shaped like an alert project).
//!
//! Lifecycle:
//!
//! - **Identifier**: a project's (or dashboard's) ID; `<project_id>/<uid>` for the
//!   rules, targets and routings in it.
//! - **Create**: `POST`.
//! - **Update**: `PUT` with every field. The project of a rule, target or
//!   routing is create-only.
//! - **Delete**: `DELETE`; an already deleted item counts as deleted.
//! - **Uncertain create**: never adopted (rules, targets and routings
//!   need not have unique names). The error says what to check.
//! - A log measure rule's matchers are a recursive union of matcher
//!   objects; the schema takes them as JSON values and the provider
//!   sends them as they are.
//! - Not managed: the order of routings (`reorder`) and alert histories.

use crate::SakuraProvider;
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::openapi_runtime::ApiError;
use crate::schema::{
    MONITORING_SUITE_ALERT_LOG_MEASURE_RULE, MONITORING_SUITE_ALERT_NOTIFICATION_ROUTING,
    MONITORING_SUITE_ALERT_NOTIFICATION_TARGET, MONITORING_SUITE_ALERT_PROJECT,
    MONITORING_SUITE_ALERT_RULE, MONITORING_SUITE_DASHBOARD,
};
use crate::transport::Transport;
use carina_plugin_sdk::protocol::types::Observation;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde::Serialize;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;

/// Which alert resource a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Project,
    Dashboard,
    Rule,
    LogMeasureRule,
    Target,
    Routing,
}

/// Alert rule fields sent as they are.
const RULE_FIELDS: &[&str] = &[
    "name",
    "query",
    "format",
    "template",
    "enabled_warning",
    "enabled_critical",
    "threshold_warning",
    "threshold_critical",
    "threshold_duration_warning",
    "threshold_duration_critical",
];

impl Kind {
    pub(crate) fn of(resource_type: &str) -> Option<Self> {
        match resource_type {
            MONITORING_SUITE_ALERT_PROJECT => Some(Self::Project),
            MONITORING_SUITE_DASHBOARD => Some(Self::Dashboard),
            MONITORING_SUITE_ALERT_RULE => Some(Self::Rule),
            MONITORING_SUITE_ALERT_LOG_MEASURE_RULE => Some(Self::LogMeasureRule),
            MONITORING_SUITE_ALERT_NOTIFICATION_TARGET => Some(Self::Target),
            MONITORING_SUITE_ALERT_NOTIFICATION_ROUTING => Some(Self::Routing),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::Project => MONITORING_SUITE_ALERT_PROJECT,
            Self::Dashboard => MONITORING_SUITE_DASHBOARD,
            Self::Rule => MONITORING_SUITE_ALERT_RULE,
            Self::LogMeasureRule => MONITORING_SUITE_ALERT_LOG_MEASURE_RULE,
            Self::Target => MONITORING_SUITE_ALERT_NOTIFICATION_TARGET,
            Self::Routing => MONITORING_SUITE_ALERT_NOTIFICATION_ROUTING,
        }
    }

    fn updatable(self) -> Vec<&'static str> {
        match self {
            Self::Project | Self::Dashboard => vec!["name", "description"],
            Self::Rule => {
                let mut keys = RULE_FIELDS.to_vec();
                keys.push("metrics_storage_id");
                keys
            }
            Self::LogMeasureRule => vec![
                "name",
                "description",
                "log_storage_id",
                "metrics_storage_id",
                "version",
                "matchers",
            ],
            Self::Target => vec!["service_type", "url", "description"],
            Self::Routing => vec![
                "notification_target_id",
                "match_labels",
                "resend_interval_minutes",
            ],
        }
    }
}

fn error(kind: Kind, error: &ApiError) -> ProviderError {
    provider_error(kind.resource_type(), error)
}

fn string(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

fn to_json<S: Serialize>(value: &S) -> Result<Json, ProviderError> {
    serde_json::to_value(value).map_err(|e| invalid(format!("unreadable response: {e}")))
}

fn parse_id(what: &str, value: &str) -> Result<i64, ProviderError> {
    value
        .parse()
        .map_err(|_| invalid(format!("{value:?} is not a {what} ID")))
}

fn parse_uid(value: &str) -> Result<uuid::Uuid, ProviderError> {
    uuid::Uuid::parse_str(value).map_err(|_| invalid(format!("{value:?} is not a UID")))
}

/// `<project_id>/<uid>`.
fn child_ids(identifier: &AppliedIdentifier) -> Result<(i64, uuid::Uuid), ProviderError> {
    let (project, uid) = identifier.as_str().split_once('/').ok_or_else(|| {
        invalid(format!(
            "{:?} is not <project_id>/<uid>",
            identifier.as_str()
        ))
    })?;
    Ok((parse_id("project", project)?, parse_uid(uid)?))
}

fn id_value(json: &Json, key: &str) -> Option<Value> {
    json.get(key)
        .and_then(Json::as_i64)
        .map(|id| string(id.to_string()))
}

fn text(json: &Json, key: &str) -> Option<Value> {
    json.get(key)
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty())
        .map(string)
}

fn project_attributes(kind: Kind, json: &Json) -> BTreeMap<String, Value> {
    let id_key = if kind == Kind::Dashboard {
        "dashboard_id"
    } else {
        "project_id"
    };
    let mut map = BTreeMap::new();
    for (key, value) in [
        ("name", text(json, "name")),
        ("description", text(json, "description")),
        (id_key, id_value(json, "id")),
        ("resource_id", id_value(json, "resource_id")),
        ("created_at", text(json, "created_at")),
    ] {
        if let Some(value) = value {
            map.insert(key.to_string(), value);
        }
    }
    map
}

fn rule_attributes(project: i64, json: &Json) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    map.insert("project_id".into(), string(project.to_string()));
    for key in [
        "name",
        "query",
        "format",
        "template",
        "threshold_warning",
        "threshold_critical",
    ] {
        if let Some(value) = text(json, key) {
            map.insert(key.into(), value);
        }
    }
    for key in ["enabled_warning", "enabled_critical", "open"] {
        if let Some(value) = json.get(key).and_then(Json::as_bool) {
            map.insert(key.into(), Value::Bool(value));
        }
    }
    for key in ["threshold_duration_warning", "threshold_duration_critical"] {
        if let Some(value) = json.get(key).and_then(Json::as_i64) {
            map.insert(key.into(), Value::Int(value));
        }
    }
    if let Some(id) = id_value(json, "metrics_storage_id") {
        map.insert("metrics_storage_id".into(), id);
    }
    if let Some(uid) = text(json, "uid") {
        map.insert("rule_id".into(), uid);
    }
    map
}

fn log_measure_rule_attributes(project: i64, json: &Json) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    map.insert("project_id".into(), string(project.to_string()));
    for key in ["name", "description"] {
        if let Some(value) = text(json, key) {
            map.insert(key.into(), value);
        }
    }
    for (object, attribute) in [
        ("log_storage", "log_storage_id"),
        ("metrics_storage", "metrics_storage_id"),
    ] {
        if let Some(id) = json.get(object).and_then(|o| id_value(o, "id")) {
            map.insert(attribute.into(), id);
        }
    }
    let rule = json.get("rule");
    if let Some(version) = rule.and_then(|r| text(r, "version")) {
        map.insert("version".into(), version);
    }
    if let Some(matchers) = rule
        .and_then(|r| r.get("query"))
        .and_then(|q| q.get("matchers"))
        .and_then(|m| serde_json::from_value::<Vec<Value>>(m.clone()).ok())
    {
        map.insert("matchers".into(), Value::List(matchers));
    }
    if let Some(uid) = text(json, "uid") {
        map.insert("log_measure_rule_id".into(), uid);
    }
    map
}

fn target_attributes(project: i64, json: &Json) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    map.insert("project_id".into(), string(project.to_string()));
    for (key, attribute) in [
        ("service_type", "service_type"),
        ("url", "url"),
        ("description", "description"),
        ("uid", "notification_target_id"),
    ] {
        if let Some(value) = text(json, key) {
            map.insert(attribute.into(), value);
        }
    }
    map
}

fn routing_attributes(project: i64, json: &Json) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    map.insert("project_id".into(), string(project.to_string()));
    if let Some(uid) = text(json, "uid") {
        map.insert("routing_id".into(), uid);
    }
    if let Some(target) = json.get("notification_target").and_then(|t| text(t, "uid")) {
        map.insert("notification_target_id".into(), target);
    }
    let labels: Vec<Value> = json
        .get("match_labels")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .map(|label| {
            Value::Map(BTreeMap::from([
                (
                    "name".to_string(),
                    text(label, "name").unwrap_or(string("")),
                ),
                (
                    "value".to_string(),
                    text(label, "value").unwrap_or(string("")),
                ),
            ]))
        })
        .collect();
    map.insert("match_labels".into(), Value::List(labels));
    if let Some(minutes) = json.get("resend_interval_minutes").and_then(Json::as_i64) {
        map.insert("resend_interval_minutes".into(), Value::Int(minutes));
    }
    if let Some(order) = json.get("order").and_then(Json::as_i64) {
        map.insert("order".into(), Value::Int(order));
    }
    map
}

fn observe<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    identifier: &AppliedIdentifier,
) -> Result<Option<BTreeMap<String, Value>>, ProviderError> {
    let api = provider.monitoring_suite();
    let result = match kind {
        Kind::Project => {
            let project = parse_id("project", identifier.as_str())?;
            api.read_alert_project(&project)
                .map(|r| to_json(&r).map(|j| project_attributes(kind, &j)))
        }
        Kind::Dashboard => {
            let dashboard = parse_id("dashboard", identifier.as_str())?;
            api.read_dashboard_project(&dashboard)
                .map(|r| to_json(&r).map(|j| project_attributes(kind, &j)))
        }
        _ => {
            let (project, uid) = child_ids(identifier)?;
            match kind {
                Kind::Rule => api
                    .read_alert_project_rule(&project, &uid)
                    .map(|r| to_json(&r).map(|j| rule_attributes(project, &j))),
                Kind::LogMeasureRule => api
                    .read_alert_project_log_measure_rule(&project, &uid)
                    .map(|r| to_json(&r).map(|j| log_measure_rule_attributes(project, &j))),
                Kind::Target => api
                    .read_alert_project_notification_target(&project, &uid)
                    .map(|r| to_json(&r).map(|j| target_attributes(project, &j))),
                _ => api
                    .read_alert_project_notification_routing(&project, &uid)
                    .map(|r| to_json(&r).map(|j| routing_attributes(project, &j))),
            }
        }
    };
    match result {
        Ok(attributes) => attributes.map(Some),
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(error(kind, &e)),
    }
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    Ok(match observe(provider, kind, identifier)? {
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

fn project_body(attrs: &Attrs) -> Result<Json, ProviderError> {
    Ok(json!({
        "name": attrs.required_string("name")?,
        "description": attrs.string("description")?.unwrap_or_default(),
    }))
}

fn rule_body(attrs: &Attrs) -> Result<Json, ProviderError> {
    let storage = parse_id(
        "metric storage",
        &attrs.required_string("metrics_storage_id")?,
    )?;
    let mut body = Map::new();
    body.insert("metrics_storage_id".into(), json!(storage));
    body.insert("query".into(), json!(attrs.required_string("query")?));
    for key in ["name", "format", "template"] {
        body.insert(key.into(), json!(attrs.string(key)?.unwrap_or_default()));
    }
    for key in ["threshold_warning", "threshold_critical"] {
        body.insert(key.into(), json!(attrs.string(key)?));
    }
    for key in ["enabled_warning", "enabled_critical"] {
        body.insert(key.into(), json!(attrs.bool_or(key, false)?));
    }
    for key in ["threshold_duration_warning", "threshold_duration_critical"] {
        body.insert(key.into(), json!(attrs.int(key)?.unwrap_or(0)));
    }
    Ok(Json::Object(body))
}

fn log_measure_rule_body(attrs: &Attrs) -> Result<Json, ProviderError> {
    let log = parse_id("log storage", &attrs.required_string("log_storage_id")?)?;
    let metrics = parse_id(
        "metric storage",
        &attrs.required_string("metrics_storage_id")?,
    )?;
    let matchers = attrs
        .json("matchers")
        .cloned()
        .ok_or_else(|| invalid("matchers is required"))?;
    Ok(json!({
        "name": attrs.string("name")?.unwrap_or_default(),
        "description": attrs.string("description")?.unwrap_or_default(),
        "log_storage_id": log,
        "metrics_storage_id": metrics,
        "rule": {
            "version": attrs.string("version")?.unwrap_or_else(|| "v1".into()),
            "query": { "matchers": matchers },
        },
    }))
}

fn target_body(attrs: &Attrs) -> Result<Json, ProviderError> {
    let mut body = Map::new();
    body.insert(
        "service_type".into(),
        json!(attrs.required_string("service_type")?),
    );
    if let Some(url) = attrs.string("url")? {
        body.insert("url".into(), json!(url));
    }
    body.insert(
        "description".into(),
        json!(attrs.string("description")?.unwrap_or_default()),
    );
    Ok(Json::Object(body))
}

fn routing_body(attrs: &Attrs) -> Result<Json, ProviderError> {
    let target = parse_uid(&attrs.required_string("notification_target_id")?)?;
    let labels: Vec<Json> = attrs
        .object_list("match_labels")?
        .unwrap_or_default()
        .iter()
        .map(|label| {
            Ok(json!({
                "name": label.required_string("name")?,
                "value": label.required_string("value")?,
            }))
        })
        .collect::<Result<_, ProviderError>>()?;
    let mut body = Map::new();
    body.insert("notification_target_uid".into(), json!(target));
    body.insert("match_labels".into(), Json::Array(labels));
    if let Some(minutes) = attrs.int("resend_interval_minutes")? {
        body.insert("resend_interval_minutes".into(), json!(minutes));
    }
    Ok(Json::Object(body))
}

fn uncertain(kind: Kind, e: &ApiError) -> ProviderError {
    ProviderError::api_error(format!(
        "the create request may have reached SAKURA Cloud ({e}); check for a new {} before \
         retrying",
        kind.resource_type()
    ))
    .for_provider(crate::PROVIDER_NAME)
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let attrs = match Attrs::desired(&request_.resource.attributes) {
        Ok(attrs) => attrs,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let api = provider.monitoring_suite();
    let rt = kind.resource_type();
    let sent = (|| -> Result<Result<String, ApiError>, ProviderError> {
        if kind == Kind::Project {
            let body = request(rt, project_body(&attrs)?)?;
            return Ok(api.create_alert_project(&body).map(|r| r.id.to_string()));
        }
        if kind == Kind::Dashboard {
            let body = request(rt, project_body(&attrs)?)?;
            return Ok(api
                .create_dashboard_project(&body)
                .map(|r| r.id.to_string()));
        }
        let project = parse_id("project", &attrs.required_string("project_id")?)?;
        let uid = match kind {
            Kind::Rule => api
                .create_alert_project_rule(&project, &request(rt, rule_body(&attrs)?)?)
                .map(|r| r.uid),
            Kind::LogMeasureRule => api
                .create_alert_project_log_measure_rule(
                    &project,
                    &request(rt, log_measure_rule_body(&attrs)?)?,
                )
                .map(|r| r.uid),
            Kind::Target => api
                .create_alert_project_notification_target(
                    &project,
                    &request(rt, target_body(&attrs)?)?,
                )
                .map(|r| r.uid),
            _ => api
                .create_alert_project_notification_routing(
                    &project,
                    &request(rt, routing_body(&attrs)?)?,
                )
                .map(|r| r.uid),
        };
        Ok(uid.map(|uid| format!("{project}/{uid}")))
    })();
    let created = match sent {
        Err(e) => return Err(attempt.not_created(e)),
        Ok(Err(e)) if e.outcome_unknown() => return Err(attempt.not_created(uncertain(kind, &e))),
        Ok(Err(e)) => return Err(attempt.not_created(error(kind, &e))),
        Ok(Ok(created)) => created,
    };
    let identifier = match AppliedIdentifier::new(created) {
        Ok(identifier) => identifier,
        Err(_) => return Err(attempt.not_created(invalid("the created item has no ID"))),
    };
    let issued = attempt.issued(identifier, Sent::AllRequestAttributes);
    match observe(provider, kind, issued.identifier()) {
        Ok(Some(attributes)) => Ok(issued.succeeded(attributes)),
        Ok(None) => {
            let cause = invalid(format!(
                "{} was created but could not be read back",
                issued.identifier().as_str()
            ));
            let observation = Observation::Read(ReadOutcome::NotFound { id: id.clone() });
            Err(issued.identifier_reported(observation, cause))
        }
        Err(error) => {
            let cause = invalid(format!(
                "{} was created but could not be read back",
                issued.identifier().as_str()
            ));
            Err(issued.identifier_reported(Observation::ReadFailed(error), cause))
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
    crate::attrs::check_patch_keys(kind.resource_type(), &request_, &kind.updatable())?;
    let state = request_.state_after_patch();
    let attrs = Attrs::persisted(&state.attributes)?;
    let api = provider.monitoring_suite();
    let rt = kind.resource_type();
    let result = match kind {
        Kind::Project => {
            let project = parse_id("project", identifier.as_str())?;
            api.update_alert_project(&project, &request(rt, project_body(&attrs)?)?)
                .map(|_| ())
        }
        Kind::Dashboard => {
            let dashboard = parse_id("dashboard", identifier.as_str())?;
            api.update_dashboard_project(&dashboard, &request(rt, project_body(&attrs)?)?)
                .map(|_| ())
        }
        _ => {
            let (project, uid) = child_ids(identifier)?;
            match kind {
                Kind::Rule => api
                    .update_alert_project_rule(&project, &uid, &request(rt, rule_body(&attrs)?)?)
                    .map(|_| ()),
                Kind::LogMeasureRule => api
                    .update_alert_project_log_measure_rule(
                        &project,
                        &uid,
                        &request(rt, log_measure_rule_body(&attrs)?)?,
                    )
                    .map(|_| ()),
                Kind::Target => api
                    .update_alert_project_notification_target(
                        &project,
                        &uid,
                        &request(rt, target_body(&attrs)?)?,
                    )
                    .map(|_| ()),
                _ => api
                    .update_alert_project_notification_routing(
                        &project,
                        &uid,
                        &request(rt, routing_body(&attrs)?)?,
                    )
                    .map(|_| ()),
            }
        }
    };
    result.map_err(|e| error(kind, &e))?;
    let attributes = observe(provider, kind, identifier)?
        .ok_or_else(|| invalid(format!("{} no longer exists", identifier.as_str())))?;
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
    kind: Kind,
    identifier: &AppliedIdentifier,
) -> Result<DeleteOutcome<Never>, ProviderError> {
    let api = provider.monitoring_suite();
    let result = match kind {
        Kind::Project => api.delete_alert_project(&parse_id("project", identifier.as_str())?),
        Kind::Dashboard => {
            api.delete_dashboard_project(&parse_id("dashboard", identifier.as_str())?)
        }
        _ => {
            let (project, uid) = child_ids(identifier)?;
            match kind {
                Kind::Rule => api.delete_alert_project_rule(&project, &uid),
                Kind::LogMeasureRule => api.delete_alert_project_log_measure_rule(&project, &uid),
                Kind::Target => api.delete_alert_project_notification_target(&project, &uid),
                _ => api.delete_alert_project_notification_routing(&project, &uid),
            }
        }
    };
    match result {
        Ok(()) => Ok(DeleteOutcome::Deleted),
        Err(e) if e.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(e) => Err(error(kind, &e)),
    }
}
