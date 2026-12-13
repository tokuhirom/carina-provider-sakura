//! API Gateway resources: `sakura.apigw.Subscription`, `.Service` and
//! `.Route`.
//!
//! Lifecycle:
//!
//! - **Identifier**: the subscription or service ID; `<service_id>/<route_id>`
//!   for a route.
//! - **Subscription**: `POST /subscriptions` returns no body, so the
//!   provider refuses to create one when a subscription with the same name
//!   exists and finds the new one by name afterwards. Only `name` changes in
//!   place; delete unsubscribes.
//! - **Service** and **Route**: `POST`, `PUT` with the whole configuration,
//!   `DELETE`. Their subscription or service is create-only.
//! - **Uncertain create**: adopted when exactly one object has the
//!   requested name (in the subscription list, the service list, or the
//!   service's route list).
//! - **Delete**: a missing object counts as deleted.
//!
//! Requests and responses use camelCase; attributes use the same names in
//! snake_case, so the provider converts names instead of mapping each
//! field by hand.

use crate::SakuraProvider;
use crate::apigw::types::{RouteDetail, ServiceDetail, ServiceDetailRequest, SubscriptionCreate};
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::openapi_runtime::ApiError;
use crate::schema::{APIGW_ROUTE, APIGW_SERVICE, APIGW_SUBSCRIPTION};
use crate::transport::Transport;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde::Serialize;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;

/// Which API Gateway resource a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Subscription,
    Service,
    Route,
}

/// Service attributes sent as they are (snake_case to camelCase).
const SERVICE_FIELDS: &[&str] = &[
    "name",
    "tags",
    "protocol",
    "host",
    "path",
    "port",
    "retries",
    "connect_timeout",
    "write_timeout",
    "read_timeout",
    "authentication",
    "cors_config",
];

/// Route attributes sent as they are.
const ROUTE_FIELDS: &[&str] = &[
    "name",
    "tags",
    "protocols",
    "path",
    "hosts",
    "methods",
    "https_redirect_status_code",
    "regex_priority",
    "strip_path",
    "preserve_host",
    "request_buffering",
    "response_buffering",
];

impl Kind {
    pub(crate) fn of(resource_type: &str) -> Option<Self> {
        match resource_type {
            APIGW_SUBSCRIPTION => Some(Self::Subscription),
            APIGW_SERVICE => Some(Self::Service),
            APIGW_ROUTE => Some(Self::Route),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::Subscription => APIGW_SUBSCRIPTION,
            Self::Service => APIGW_SERVICE,
            Self::Route => APIGW_ROUTE,
        }
    }

    fn updatable(self) -> Vec<&'static str> {
        match self {
            Self::Subscription => vec!["name"],
            Self::Service => SERVICE_FIELDS.to_vec(),
            Self::Route => {
                let mut keys = ROUTE_FIELDS.to_vec();
                keys.push("ip_restriction");
                keys
            }
        }
    }
}

fn error(kind: Kind, error: &ApiError) -> ProviderError {
    provider_error(kind.resource_type(), error)
}

fn uuid(value: &str, what: &str) -> Result<uuid::Uuid, ProviderError> {
    uuid::Uuid::parse_str(value).map_err(|_| invalid(format!("{value:?} is not a {what} ID")))
}

fn applied(value: String) -> Result<AppliedIdentifier, ProviderError> {
    AppliedIdentifier::new(value).map_err(|_| invalid("empty identifier"))
}

/// `<service_id>/<route_id>`.
fn route_ids(identifier: &AppliedIdentifier) -> Result<(uuid::Uuid, uuid::Uuid), ProviderError> {
    let (service, route) = identifier.as_str().split_once('/').ok_or_else(|| {
        invalid(format!(
            "{:?} is not <service_id>/<route_id>",
            identifier.as_str()
        ))
    })?;
    Ok((uuid(service, "service")?, uuid(route, "route")?))
}

fn camel(snake: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in snake.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

fn snake(camel: &str) -> String {
    let mut out = String::new();
    for c in camel.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Rename every object key with `rename`, recursively; nulls are dropped.
fn rename_keys(json: &Json, rename: fn(&str) -> String) -> Json {
    match json {
        Json::Object(map) => Json::Object(
            map.iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (rename(k), rename_keys(v, rename)))
                .collect(),
        ),
        Json::Array(items) => Json::Array(items.iter().map(|v| rename_keys(v, rename)).collect()),
        other => other.clone(),
    }
}

/// JSON from the API as a Carina value.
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

/// The desired attributes `keys` as a camelCase request object.
fn request_object(attrs: &Attrs, keys: &[&str]) -> Map<String, Json> {
    keys.iter()
        .filter_map(|key| attrs.json(key).map(|v| (camel(key), rename_keys(v, camel))))
        .collect()
}

/// A response object as attributes: snake_case keys, limited to `keys`,
/// empty lists left out (an unset list reads back unset).
fn observed<T: Serialize>(
    response: &T,
    keys: &[&str],
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let json = serde_json::to_value(response)
        .map_err(|e| invalid(format!("cannot read the response: {e}")))?;
    let json = rename_keys(&json, snake);
    let mut map = BTreeMap::new();
    for key in keys {
        match json.get(*key) {
            Some(Json::Array(items)) if items.is_empty() => {}
            Some(v) => {
                if let Some(v) = value(v) {
                    map.insert(key.to_string(), v);
                }
            }
            None => {}
        }
    }
    Ok(map)
}

fn string(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

// -- Subscription ---------------------------------------------------------------

fn subscription_attributes(
    subscription: &crate::apigw::types::Subscription,
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let mut map = observed(subscription, &["name", "plan_id", "monthly_request"])?;
    if let Some(id) = subscription.id {
        map.insert("subscription_id".into(), string(id.to_string()));
    }
    if let Some(resource_id) = subscription.resource_id {
        map.insert("resource_id".into(), string(resource_id.to_string()));
    }
    Ok(map)
}

fn subscriptions<T: Transport>(
    provider: &SakuraProvider<T>,
) -> Result<Vec<crate::apigw::types::Subscription>, ProviderError> {
    provider
        .apigw()
        .get_subscriptions()
        .map(|r| r.apigw.subscriptions)
        .map_err(|e| error(Kind::Subscription, &e))
}

fn subscriptions_named<T: Transport>(
    provider: &SakuraProvider<T>,
    name: &str,
) -> Result<Vec<crate::apigw::types::Subscription>, ProviderError> {
    Ok(subscriptions(provider)?
        .into_iter()
        .filter(|s| s.name.as_deref().map(String::as_str) == Some(name))
        .collect())
}

/// Report an uncertain create of `name` when nothing could be adopted.
fn uncertain(kind: Kind, name: &str, e: &ApiError) -> ProviderError {
    ProviderError::api_error(format!(
        "the create request may have reached SAKURA Cloud ({e}); check for {} {name:?} before \
         retrying",
        kind.resource_type()
    ))
    .for_provider(crate::PROVIDER_NAME)
}

/// Finish a create whose object was found as `identifier`.
fn finish<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    identifier: AppliedIdentifier,
    result: Result<(), ApiError>,
    attempt: CreateAttempt,
) -> Result<CreateStep<Never>, CreateVerdict<Never>> {
    let issued = attempt.issued(identifier, Sent::AllRequestAttributes);
    let observed = observe(provider, kind, issued.identifier());
    match (result, observed) {
        (Ok(()), Ok(Some(attributes))) => Ok(issued.succeeded(attributes)),
        (result, _) => {
            let cause = match result {
                Err(e) => error(kind, &e),
                Ok(()) => invalid(format!(
                    "{} was created but could not be read back",
                    issued.identifier().as_str()
                )),
            };
            let observation = match read(provider, kind, id, issued.identifier()) {
                Ok(outcome) => Observation::Read(outcome),
                Err(error) => Observation::ReadFailed(error),
            };
            Err(issued.identifier_reported(observation, cause))
        }
    }
}

fn create_subscription<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<Never>, CreateVerdict<Never>> {
    let kind = Kind::Subscription;
    let built = (|| {
        let name = attrs.required_string("name")?;
        let plan = uuid(&attrs.required_string("plan_id")?, "plan")?;
        let body: SubscriptionCreate = request(
            kind.resource_type(),
            json!({ "planId": plan, "name": name }),
        )?;
        // The create response has no ID: the name must identify the new one.
        if !subscriptions_named(provider, &name)?.is_empty() {
            return Err(invalid(format!(
                "a subscription named {name:?} already exists; import it instead of creating \
                 another"
            )));
        }
        Ok((name, body))
    })();
    let (name, body) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let result = provider.apigw().subscribe(&body);
    if let Err(e) = &result
        && !e.outcome_unknown()
    {
        return Err(attempt.not_created(error(kind, e)));
    }
    let found = subscriptions_named(provider, &name)
        .ok()
        .and_then(|found| match &found[..] {
            [one] => one.id,
            _ => None,
        });
    match (found, result) {
        (Some(found), result) => match applied(found.to_string()) {
            Ok(identifier) => finish(provider, kind, id, identifier, result, attempt),
            Err(e) => Err(attempt.not_created(e)),
        },
        (None, Err(e)) => Err(attempt.not_created(uncertain(kind, &name, &e))),
        (None, Ok(())) => Err(attempt.not_created(invalid(format!(
            "subscribed, but no single subscription named {name:?} was found; import the new \
             one"
        )))),
    }
}

// -- Service and route ------------------------------------------------------------

fn service_body(attrs: &Attrs) -> Map<String, Json> {
    request_object(attrs, SERVICE_FIELDS)
}

fn route_body(attrs: &Attrs) -> Result<Map<String, Json>, ProviderError> {
    let mut body = request_object(attrs, ROUTE_FIELDS);
    // The schema defaults of the fields the API requires, for callers that
    // leave them out.
    body.entry("protocols").or_insert(json!("https"));
    body.entry("methods")
        .or_insert(json!(crate::schema::APIGW_ALL_METHODS));
    if let Some(restriction) = attrs.block("ip_restriction")? {
        body.insert(
            "ipRestrictionConfig".into(),
            json!({
                "protocols": "https",
                "restrictedBy": restriction.required_string("restricted_by")?,
                "ips": restriction.json("ips").cloned().unwrap_or(json!([])),
            }),
        );
    }
    Ok(body)
}

fn service_attributes(
    service: &crate::apigw::types::ServiceDetailResponse,
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let mut map = observed(service, SERVICE_FIELDS)?;
    // The API fills CORS defaults in; an unset field reads back unset.
    if let Some(Value::Map(cors)) = map.get_mut("cors_config") {
        if cors.get("max_age") == Some(&Value::Int(0)) {
            cors.remove("max_age");
        }
        let all: Vec<Value> = crate::schema::APIGW_ALL_METHODS
            .iter()
            .map(|m| Value::String(m.to_string()))
            .collect();
        if cors.get("access_control_allow_methods") == Some(&Value::List(all)) {
            cors.remove("access_control_allow_methods");
        }
    }
    map.insert(
        "subscription_id".into(),
        string(service.subscription.id.to_string()),
    );
    if let Some(id) = service.id {
        map.insert("service_id".into(), string(id.to_string()));
    }
    if let Some(host) = &service.route_host {
        map.insert("route_host".into(), string(host.to_string()));
    }
    if let Some(created) = service.created_at {
        map.insert("created_at".into(), string(created.to_rfc3339()));
    }
    Ok(map)
}

fn route_attributes(
    service: &uuid::Uuid,
    route: &RouteDetail,
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let mut map = observed(route, ROUTE_FIELDS)?;
    map.insert("service_id".into(), string(service.to_string()));
    if let Some(id) = route.id {
        map.insert("route_id".into(), string(id.to_string()));
    }
    if let Some(host) = &route.host {
        map.insert("host".into(), string(host.clone()));
    }
    if let Some(created) = route.created_at {
        map.insert("created_at".into(), string(created.to_rfc3339()));
    }
    if let Some(restriction) = &route.ip_restriction_config {
        let json = serde_json::to_value(restriction)
            .map_err(|e| invalid(format!("cannot read the route: {e}")))?;
        let mut block = BTreeMap::new();
        if let Some(by) = json.get("restrictedBy").and_then(value) {
            block.insert("restricted_by".to_string(), by);
        }
        if let Some(ips) = json.get("ips").and_then(value) {
            block.insert("ips".to_string(), ips);
        }
        map.insert("ip_restriction".into(), Value::Map(block));
    }
    Ok(map)
}

fn create_service<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<Never>, CreateVerdict<Never>> {
    let kind = Kind::Service;
    let built = (|| {
        let name = attrs.required_string("name")?;
        let subscription = uuid(&attrs.required_string("subscription_id")?, "subscription")?;
        let mut body = service_body(attrs);
        body.insert("subscription".into(), json!({ "id": subscription }));
        let body: ServiceDetailRequest = request(kind.resource_type(), Json::Object(body))?;
        Ok((name, body))
    })();
    let (name, body) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let result = provider.apigw().add_service(&body);
    let created = match &result {
        Ok(r) => r.apigw.service.as_ref().and_then(|s| {
            serde_json::to_value(s)
                .ok()
                .and_then(|v| v.get("id")?.as_str().map(str::to_string))
        }),
        Err(e) if e.outcome_unknown() => provider.apigw().get_services().ok().and_then(|r| {
            let mut named = r
                .apigw
                .services
                .iter()
                .filter(|s| s.name.as_str() == name)
                .filter_map(|s| s.id);
            match (named.next(), named.next()) {
                (Some(one), None) => Some(one.to_string()),
                _ => None,
            }
        }),
        Err(e) => return Err(attempt.not_created(error(kind, e))),
    };
    let result = result.map(|_| ());
    match (created, result) {
        (Some(created), result) => match applied(created) {
            Ok(identifier) => finish(provider, kind, id, identifier, result, attempt),
            Err(e) => Err(attempt.not_created(e)),
        },
        (None, Err(e)) => Err(attempt.not_created(uncertain(kind, &name, &e))),
        (None, Ok(())) => Err(attempt.not_created(invalid("the created service has no ID"))),
    }
}

fn create_route<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<Never>, CreateVerdict<Never>> {
    let kind = Kind::Route;
    let built = (|| {
        let name = attrs.required_string("name")?;
        let service = uuid(&attrs.required_string("service_id")?, "service")?;
        let body: RouteDetail = request(kind.resource_type(), Json::Object(route_body(attrs)?))?;
        Ok((name, service, body))
    })();
    let (name, service, body) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let result = provider.apigw().add_route(&service, &body);
    let created = match &result {
        Ok(r) => r.apigw.route.as_ref().and_then(|r| r.id),
        Err(e) if e.outcome_unknown() => provider
            .apigw()
            .get_service_routes(&service)
            .ok()
            .and_then(|r| {
                let mut named = r
                    .apigw
                    .routes
                    .iter()
                    .filter(|r| r.name.as_str() == name)
                    .filter_map(|r| r.id);
                match (named.next(), named.next()) {
                    (Some(one), None) => Some(one),
                    _ => None,
                }
            }),
        Err(e) => return Err(attempt.not_created(error(kind, e))),
    };
    let result = result.map(|_| ());
    match (created, result) {
        (Some(route), result) => match applied(format!("{service}/{route}")) {
            Ok(identifier) => finish(provider, kind, id, identifier, result, attempt),
            Err(e) => Err(attempt.not_created(e)),
        },
        (None, Err(e)) => Err(attempt.not_created(uncertain(kind, &name, &e))),
        (None, Ok(())) => Err(attempt.not_created(invalid("the created route has no ID"))),
    }
}

// -- Operations -----------------------------------------------------------------------

fn observe<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    identifier: &AppliedIdentifier,
) -> Result<Option<BTreeMap<String, Value>>, ProviderError> {
    match kind {
        Kind::Subscription => {
            let id = uuid(identifier.as_str(), "subscription")?;
            subscriptions(provider)?
                .iter()
                .find(|s| s.id == Some(id))
                .map(subscription_attributes)
                .transpose()
        }
        Kind::Service => {
            let id = uuid(identifier.as_str(), "service")?;
            match provider.apigw().get_service_by_id(&id) {
                Ok(r) => r.apigw.service.as_ref().map(service_attributes).transpose(),
                Err(e) if e.is_not_found() => Ok(None),
                Err(e) => Err(error(kind, &e)),
            }
        }
        Kind::Route => {
            let (service, route) = route_ids(identifier)?;
            match provider.apigw().get_route(&service, &route) {
                Ok(r) => r
                    .apigw
                    .route
                    .as_ref()
                    .map(|r| route_attributes(&service, r))
                    .transpose(),
                Err(e) if e.is_not_found() => Ok(None),
                Err(e) => Err(error(kind, &e)),
            }
        }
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

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<Never>, CreateVerdict<Never>> {
    let attrs = match Attrs::desired(&request_.resource.attributes) {
        Ok(attrs) => attrs,
        Err(e) => return Err(attempt.not_created(e)),
    };
    match kind {
        Kind::Subscription => create_subscription(provider, id, &attrs, attempt),
        Kind::Service => create_service(provider, id, &attrs, attempt),
        Kind::Route => create_route(provider, id, &attrs, attempt),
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
    let result = match kind {
        Kind::Subscription => {
            let subscription = uuid(identifier.as_str(), "subscription")?;
            let body = request(
                kind.resource_type(),
                json!({ "name": attrs.required_string("name")? }),
            )?;
            provider.apigw().update_subscription(&subscription, &body)
        }
        Kind::Service => {
            let service = uuid(identifier.as_str(), "service")?;
            let body: ServiceDetail =
                request(kind.resource_type(), Json::Object(service_body(&attrs)))?;
            provider.apigw().update_service(&service, &body)
        }
        Kind::Route => {
            let (service, route) = route_ids(identifier)?;
            let body: RouteDetail =
                request(kind.resource_type(), Json::Object(route_body(&attrs)?))?;
            provider.apigw().update_route(&service, &route, &body)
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
    let result = match kind {
        Kind::Subscription => provider
            .apigw()
            .unsubscribe(&uuid(identifier.as_str(), "subscription")?),
        Kind::Service => provider
            .apigw()
            .delete_service(&uuid(identifier.as_str(), "service")?),
        Kind::Route => {
            let (service, route) = route_ids(identifier)?;
            provider.apigw().delete_route(&service, &route)
        }
    };
    match result {
        Ok(()) => Ok(DeleteOutcome::Deleted),
        Err(e) if e.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(e) => Err(error(kind, &e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_convert_between_cases() {
        assert_eq!(camel("connect_timeout"), "connectTimeout");
        assert_eq!(
            camel("access_control_allow_methods"),
            "accessControlAllowMethods"
        );
        assert_eq!(
            snake("httpsRedirectStatusCode"),
            "https_redirect_status_code"
        );
        assert_eq!(snake(&camel("regex_priority")), "regex_priority");
    }

    #[test]
    fn route_identifiers_are_checked() {
        let ok = AppliedIdentifier::new(
            "8e2f6d0a-1a2b-4c3d-8e9f-0a1b2c3d4e5f/0f6b3a7e-6c1d-4a51-9c39-1f0d6f7b8a10",
        )
        .unwrap();
        assert!(route_ids(&ok).is_ok());
        for bad in ["8e2f6d0a-1a2b-4c3d-8e9f-0a1b2c3d4e5f", "a/b"] {
            assert!(
                route_ids(&AppliedIdentifier::new(bad).unwrap()).is_err(),
                "{bad}"
            );
        }
    }
}
