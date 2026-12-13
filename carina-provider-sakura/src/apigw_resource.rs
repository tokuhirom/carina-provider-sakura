//! API Gateway resources: `sakura.apigw.Subscription`, `.Service` and
//! `.Route`, `.Group`, `.User`, `.Domain`, `.Cert` and `.Oidc`.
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
//! - **Domain** and **Cert**: there is no single-object `GET`, so they
//!   are read from the list. Only a domain's certificate changes in place.
//!   A certificate's PEM material is write-only; `PUT` merges it into the
//!   stored certificate, so an RSA or ECDSA pair cannot be removed.
//! - **Oidc**: the client secret is write-only; `PUT` needs it, so every
//!   update sends the value Carina re-sends with the change.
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
use crate::schema::{
    APIGW_CERT, APIGW_DOMAIN, APIGW_GROUP, APIGW_OIDC, APIGW_ROUTE, APIGW_SERVICE,
    APIGW_SUBSCRIPTION, APIGW_USER,
};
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
    Group,
    User,
    Domain,
    Cert,
    Oidc,
}

/// User attributes sent with the user itself (not its groups or
/// credentials).
const USER_FIELDS: &[&str] = &["name", "custom_id", "tags", "ip_restriction"];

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
            APIGW_GROUP => Some(Self::Group),
            APIGW_USER => Some(Self::User),
            APIGW_DOMAIN => Some(Self::Domain),
            APIGW_CERT => Some(Self::Cert),
            APIGW_OIDC => Some(Self::Oidc),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::Subscription => APIGW_SUBSCRIPTION,
            Self::Service => APIGW_SERVICE,
            Self::Route => APIGW_ROUTE,
            Self::Group => APIGW_GROUP,
            Self::User => APIGW_USER,
            Self::Domain => APIGW_DOMAIN,
            Self::Cert => APIGW_CERT,
            Self::Oidc => APIGW_OIDC,
        }
    }

    fn updatable(self) -> Vec<&'static str> {
        match self {
            Self::Subscription => vec!["name"],
            Self::Service => {
                let mut keys = SERVICE_FIELDS.to_vec();
                keys.push(OIDC_ID);
                keys
            }
            Self::Route => {
                let mut keys = ROUTE_FIELDS.to_vec();
                keys.push("ip_restriction");
                keys.extend([
                    AUTHORIZED_GROUPS,
                    REQUEST_TRANSFORMATION,
                    RESPONSE_TRANSFORMATION,
                ]);
                keys
            }
            Self::Group => vec!["name", "tags"],
            Self::User => {
                let mut keys = USER_FIELDS.to_vec();
                keys.extend([GROUP_IDS, AUTHENTICATION]);
                keys
            }
            Self::Domain => vec!["certificate_id"],
            Self::Cert => CERT_KINDS.to_vec(),
            Self::Oidc => {
                let mut keys = OIDC_FIELDS.to_vec();
                keys.push(CLIENT_SECRET);
                keys
            }
        }
    }
}

const AUTHORIZED_GROUPS: &str = "authorized_group_ids";
const OIDC_ID: &str = "oidc_id";
const REQUEST_TRANSFORMATION: &str = "request_transformation";
const RESPONSE_TRANSFORMATION: &str = "response_transformation";
const CLIENT_SECRET: &str = "client_secret";

/// OIDC attributes sent and read as they are (the client secret is
/// write-only).
const OIDC_FIELDS: &[&str] = &[
    "name",
    "authentication_methods",
    "issuer",
    "client_id",
    "scopes",
    "token_audiences",
    "hide_credentials",
    "use_session",
];
const GROUP_IDS: &str = "group_ids";
const AUTHENTICATION: &str = "authentication";
/// The certificate pairs of a `sakura.apigw.Cert`.
const CERT_KINDS: [&str; 2] = ["rsa", "ecdsa"];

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
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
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
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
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

fn ip_restriction_body(attrs: &Attrs) -> Result<Option<Json>, ProviderError> {
    Ok(match attrs.block("ip_restriction")? {
        None => None,
        Some(restriction) => Some(json!({
            "protocols": "https",
            "restrictedBy": restriction.required_string("restricted_by")?,
            "ips": restriction.json("ips").cloned().unwrap_or(json!([])),
        })),
    })
}

fn observed_ip_restriction<T: Serialize>(restriction: &T) -> Result<Value, ProviderError> {
    let json = serde_json::to_value(restriction)
        .map_err(|e| invalid(format!("cannot read the IP restriction: {e}")))?;
    let mut block = BTreeMap::new();
    if let Some(by) = json.get("restrictedBy").and_then(value) {
        block.insert("restricted_by".to_string(), by);
    }
    if let Some(ips) = json.get("ips").and_then(value) {
        block.insert("ips".to_string(), ips);
    }
    Ok(Value::Map(block))
}

fn service_body(attrs: &Attrs) -> Result<Map<String, Json>, ProviderError> {
    let mut body = request_object(attrs, SERVICE_FIELDS);
    if let Some(oidc) = attrs.string(OIDC_ID)? {
        body.insert(
            "oidc".into(),
            json!({ "id": uuid(&oidc, "OIDC settings")? }),
        );
    }
    Ok(body)
}

fn route_body(attrs: &Attrs) -> Result<Map<String, Json>, ProviderError> {
    let mut body = request_object(attrs, ROUTE_FIELDS);
    // The schema defaults of the fields the API requires, for callers that
    // leave them out.
    body.entry("protocols").or_insert(json!("https"));
    body.entry("methods")
        .or_insert(json!(crate::schema::APIGW_ALL_METHODS));
    if let Some(restriction) = ip_restriction_body(attrs)? {
        body.insert("ipRestrictionConfig".into(), restriction);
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
    if let Some(oidc) = service.oidc.as_ref().and_then(|o| o.id) {
        map.insert(OIDC_ID.into(), string(oidc.to_string()));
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
        map.insert(
            "ip_restriction".into(),
            observed_ip_restriction(restriction)?,
        );
    }
    Ok(map)
}

fn create_service<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::Service;
    let built = (|| {
        let name = attrs.required_string("name")?;
        let subscription = uuid(&attrs.required_string("subscription_id")?, "subscription")?;
        let mut body = service_body(attrs)?;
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
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::Route;
    let built = (|| {
        let name = attrs.required_string("name")?;
        let service = uuid(&attrs.required_string("service_id")?, "service")?;
        let body: RouteDetail = request(kind.resource_type(), Json::Object(route_body(attrs)?))?;
        let authorized = authorized_groups(attrs)?;
        Ok((name, service, body, authorized))
    })();
    let (name, service, body, authorized) = match built {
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
    let mut result = match (result, created) {
        (Ok(_), Some(route)) if !authorized.is_empty() => {
            put_authorization(provider, &service, &route, &authorized)
        }
        (result, _) => result.map(|_| ()),
    };
    if let (Ok(()), Some(route)) = (&result, created) {
        for key in [REQUEST_TRANSFORMATION, RESPONSE_TRANSFORMATION] {
            if result.is_ok() && attrs.json(key).is_some() {
                result = put_transformation(provider, &service, &route, key, attrs);
            }
        }
    }
    match (created, result) {
        (Some(route), result) => match applied(format!("{service}/{route}")) {
            Ok(identifier) => finish(provider, kind, id, identifier, result, attempt),
            Err(e) => Err(attempt.not_created(e)),
        },
        (None, Err(e)) => Err(attempt.not_created(uncertain(kind, &name, &e))),
        (None, Ok(())) => Err(attempt.not_created(invalid("the created route has no ID"))),
    }
}

// -- Route authorization --------------------------------------------------------------

/// `authorized_group_ids` as group IDs.
fn authorized_groups(attrs: &Attrs) -> Result<Vec<uuid::Uuid>, ProviderError> {
    attrs
        .string_list(AUTHORIZED_GROUPS)?
        .unwrap_or_default()
        .iter()
        .map(|id| uuid(id, "group"))
        .collect()
}

/// Allow only `groups`, or turn the route's ACL off when it is empty.
fn put_authorization<T: Transport>(
    provider: &SakuraProvider<T>,
    service: &uuid::Uuid,
    route: &uuid::Uuid,
    groups: &[uuid::Uuid],
) -> Result<(), ApiError> {
    use crate::apigw::types::{RouteAuthorization, RouteAuthorizationDetail};
    // Build the variant directly: the request is an untagged enum whose
    // first variant would swallow a JSON body and drop `groups`.
    let body = if groups.is_empty() {
        RouteAuthorizationDetail::Variant0 {
            is_acl_enabled: false,
        }
    } else {
        RouteAuthorizationDetail::Variant1 {
            is_acl_enabled: true,
            groups: groups
                .iter()
                .map(|id| RouteAuthorization {
                    enabled: Some(true),
                    id: Some(*id),
                    name: None,
                })
                .collect(),
        }
    };
    provider
        .apigw()
        .upsert_route_authorization(service, route, &body)
}

// -- Route transformations -------------------------------------------------------------

/// `json` without nulls, empty lists and empty objects; `None` when nothing
/// is left. An unset transformation reads back as empty blocks.
fn prune(json: &Json) -> Option<Json> {
    match json {
        Json::Null => None,
        Json::Array(items) if items.is_empty() => None,
        Json::Array(items) => Some(Json::Array(items.iter().filter_map(prune).collect())),
        Json::Object(map) => {
            let map: Map<String, Json> = map
                .iter()
                .filter_map(|(k, v)| prune(v).map(|v| (k.clone(), v)))
                .collect();
            (!map.is_empty()).then_some(Json::Object(map))
        }
        other => Some(other.clone()),
    }
}

/// Set the route's request or response transformation to `key`'s value,
/// or clear it when the attribute is unset.
fn put_transformation<T: Transport>(
    provider: &SakuraProvider<T>,
    service: &uuid::Uuid,
    route: &uuid::Uuid,
    key: &str,
    attrs: &Attrs,
) -> Result<(), ApiError> {
    let body = attrs
        .json(key)
        .map(|v| rename_keys(v, camel))
        .unwrap_or_else(|| json!({}));
    let invalid_body = |e: serde_json::Error| ApiError::Encode {
        operation: "upsertTransformation",
        reason: format!("invalid {key}: {e}"),
    };
    if key == REQUEST_TRANSFORMATION {
        let body = serde_json::from_value(body).map_err(invalid_body)?;
        provider
            .apigw()
            .upsert_request_transformation(service, route, &body)
    } else {
        let body = serde_json::from_value(body).map_err(invalid_body)?;
        provider
            .apigw()
            .upsert_response_transformation(service, route, &body)
    }
}

/// The route's transformations as attributes.
fn observed_transformations<T: Transport>(
    provider: &SakuraProvider<T>,
    service: &uuid::Uuid,
    route: &uuid::Uuid,
    map: &mut BTreeMap<String, Value>,
) -> Result<(), ApiError> {
    let as_attribute = |json: Json| prune(&rename_keys(&json, snake)).and_then(|j| value(&j));
    let request = provider
        .apigw()
        .get_request_transformation(service, route)?
        .apigw
        .request_transformation;
    let request = request.and_then(|t| serde_json::to_value(t).ok());
    if let Some(v) = request.and_then(as_attribute) {
        map.insert(REQUEST_TRANSFORMATION.into(), v);
    }
    let response = provider
        .apigw()
        .get_response_transformation(service, route)?
        .apigw
        .response_transformation;
    let response = response.and_then(|t| serde_json::to_value(t).ok());
    if let Some(v) = response.and_then(as_attribute) {
        map.insert(RESPONSE_TRANSFORMATION.into(), v);
    }
    Ok(())
}

// -- Group and user ---------------------------------------------------------------------

fn group_body(attrs: &Attrs) -> Map<String, Json> {
    request_object(attrs, &["name", "tags"])
}

fn group_attributes(
    group: &crate::apigw::types::Group,
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let mut map = observed(group, &["name", "tags"])?;
    if let Some(id) = group.id {
        map.insert("group_id".into(), string(id.to_string()));
    }
    if let Some(created) = group.created_at {
        map.insert("created_at".into(), string(created.to_rfc3339()));
    }
    Ok(map)
}

fn oidc_body(attrs: &Attrs, client_secret: String) -> Map<String, Json> {
    let mut body = request_object(attrs, OIDC_FIELDS);
    body.insert("clientSecret".into(), json!(client_secret));
    body
}

fn oidc_attributes(
    oidc: &crate::apigw::types::OidcDetail,
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let mut map = observed(oidc, OIDC_FIELDS)?;
    if let Some(id) = oidc.id {
        map.insert(OIDC_ID.into(), string(id.to_string()));
    }
    if let Some(created) = oidc.created_at {
        map.insert("created_at".into(), string(created.to_rfc3339()));
    }
    Ok(map)
}

/// The client secret Carina sent with an update: `PUT` replaces the whole
/// settings, secret included, and Carina re-sends write-only values with
/// every change.
fn sent_client_secret(request_: &UpdateRequest) -> Result<String, ProviderError> {
    let op = request_
        .patch
        .ops
        .iter()
        .find(|op| op.key() == CLIENT_SECRET);
    match op.and_then(|op| op.sent_value()) {
        Some(Value::String(secret)) if !secret.is_empty() => Ok(secret.clone()),
        _ => Err(invalid(
            "client_secret was not sent with the update; set it in the configuration",
        )),
    }
}

fn create_oidc<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::Oidc;
    let built = (|| {
        let name = attrs.required_string("name")?;
        let secret = attrs.required_string(CLIENT_SECRET)?;
        let body = request(kind.resource_type(), Json::Object(oidc_body(attrs, secret)))?;
        Ok((name, body))
    })();
    let (name, body) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let result = provider.apigw().add_oidc(&body);
    let created = match &result {
        Ok(r) => r.apigw.oidc.as_ref().and_then(|o| o.id),
        Err(e) if e.outcome_unknown() => provider.apigw().get_oidc().ok().and_then(|r| {
            let mut named = r
                .apigw
                .oidcs
                .iter()
                .filter(|o| o.name.as_str() == name)
                .filter_map(|o| o.id);
            match (named.next(), named.next()) {
                (Some(one), None) => Some(one),
                _ => None,
            }
        }),
        Err(e) => return Err(attempt.not_created(error(kind, e))),
    };
    match (created, result.map(|_| ())) {
        (Some(oidc), result) => match applied(oidc.to_string()) {
            Ok(identifier) => finish(provider, kind, id, identifier, result, attempt),
            Err(e) => Err(attempt.not_created(e)),
        },
        (None, Err(e)) => Err(attempt.not_created(uncertain(kind, &name, &e))),
        (None, Ok(())) => Err(attempt.not_created(invalid("the created OIDC settings have no ID"))),
    }
}

fn create_group<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::Group;
    let built = (|| {
        let name = attrs.required_string("name")?;
        let body = request(kind.resource_type(), Json::Object(group_body(attrs)))?;
        Ok((name, body))
    })();
    let (name, body) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let result = provider.apigw().add_group(&body);
    let created = match &result {
        Ok(r) => r.apigw.group.as_ref().and_then(|g| g.id),
        Err(e) if e.outcome_unknown() => provider.apigw().get_groups().ok().and_then(|r| {
            let mut named = r
                .apigw
                .groups
                .iter()
                .filter(|g| g.name.as_str() == name)
                .filter_map(|g| g.id);
            match (named.next(), named.next()) {
                (Some(one), None) => Some(one),
                _ => None,
            }
        }),
        Err(e) => return Err(attempt.not_created(error(kind, e))),
    };
    match (created, result.map(|_| ())) {
        (Some(group), result) => match applied(group.to_string()) {
            Ok(identifier) => finish(provider, kind, id, identifier, result, attempt),
            Err(e) => Err(attempt.not_created(e)),
        },
        (None, Err(e)) => Err(attempt.not_created(uncertain(kind, &name, &e))),
        (None, Ok(())) => Err(attempt.not_created(invalid("the created group has no ID"))),
    }
}

fn user_body(attrs: &Attrs) -> Result<Map<String, Json>, ProviderError> {
    let mut body = request_object(attrs, &["name", "tags"]);
    if let Some(custom_id) = attrs.string("custom_id")? {
        body.insert("customID".into(), json!(custom_id));
    }
    if let Some(restriction) = ip_restriction_body(attrs)? {
        body.insert("ipRestrictionConfig".into(), restriction);
    }
    Ok(body)
}

/// The credentials request from the `authentication` block as Carina sent
/// it (write-only values in plain text).
fn authentication_body(authentication: &Json) -> Result<Json, ProviderError> {
    let block = |key: &str| authentication.get(key).filter(|v| !v.is_null());
    let field = |block: &Json, key: &str| -> Result<Json, ProviderError> {
        block
            .get(key)
            .filter(|v| v.is_string())
            .cloned()
            .ok_or_else(|| invalid(format!("authentication: {key} is required")))
    };
    let mut body = Map::new();
    if let Some(basic) = block("basic_auth") {
        body.insert(
            "basicAuth".into(),
            json!({ "userName": field(basic, "username")?, "password": field(basic, "password")? }),
        );
    }
    if let Some(jwt) = block("jwt") {
        body.insert(
            "jwt".into(),
            json!({
                "key": field(jwt, "key")?,
                "secret": field(jwt, "secret")?,
                "algorithm": field(jwt, "algorithm")?,
            }),
        );
    }
    if let Some(hmac) = block("hmac_auth") {
        body.insert(
            "hmacAuth".into(),
            json!({ "userName": field(hmac, "username")?, "secret": field(hmac, "secret")? }),
        );
    }
    Ok(Json::Object(body))
}

/// The credentials as observed, without their secrets.
fn observed_authentication(
    authentication: &crate::apigw::types::UserAuthentication,
) -> Result<Option<Value>, ProviderError> {
    let json = serde_json::to_value(authentication)
        .map_err(|e| invalid(format!("cannot read the credentials: {e}")))?;
    let mut map = BTreeMap::new();
    let text = |block: &Json, key: &str| block.get(key).and_then(Json::as_str).map(string);
    if let Some(basic) = json.get("basicAuth").filter(|v| v.is_object()) {
        let mut b = BTreeMap::new();
        if let Some(v) = text(basic, "userName") {
            b.insert("username".to_string(), v);
        }
        map.insert("basic_auth".to_string(), Value::Map(b));
    }
    if let Some(jwt) = json.get("jwt").filter(|v| v.is_object()) {
        let mut b = BTreeMap::new();
        for (from, to) in [("key", "key"), ("algorithm", "algorithm")] {
            if let Some(v) = text(jwt, from) {
                b.insert(to.to_string(), v);
            }
        }
        map.insert("jwt".to_string(), Value::Map(b));
    }
    if let Some(hmac) = json.get("hmacAuth").filter(|v| v.is_object()) {
        let mut b = BTreeMap::new();
        if let Some(v) = text(hmac, "userName") {
            b.insert("username".to_string(), v);
        }
        map.insert("hmac_auth".to_string(), Value::Map(b));
    }
    Ok((!map.is_empty()).then_some(Value::Map(map)))
}

fn put_authentication<T: Transport>(
    provider: &SakuraProvider<T>,
    user: &uuid::Uuid,
    body: Json,
) -> Result<(), ApiError> {
    match serde_json::from_value(body) {
        Ok(body) => provider.apigw().upsert_user_authentication(user, &body),
        Err(e) => Err(ApiError::Encode {
            operation: "upsertUserAuthentication",
            reason: e.to_string(),
        }),
    }
}

/// Assign or unassign groups so that the user is in exactly `desired`.
fn put_groups<T: Transport>(
    provider: &SakuraProvider<T>,
    user: &uuid::Uuid,
    current: &[uuid::Uuid],
    desired: &[uuid::Uuid],
) -> Result<(), ApiError> {
    let mut changes: Vec<Json> = desired
        .iter()
        .filter(|id| !current.contains(id))
        .map(|id| json!({ "id": id, "isAssigned": true }))
        .collect();
    changes.extend(
        current
            .iter()
            .filter(|id| !desired.contains(id))
            .map(|id| json!({ "id": id, "isAssigned": false })),
    );
    if changes.is_empty() {
        return Ok(());
    }
    match serde_json::from_value(Json::Array(changes)) {
        Ok(body) => provider.apigw().update_user_group(user, &body),
        Err(e) => Err(ApiError::Encode {
            operation: "updateUserGroup",
            reason: e.to_string(),
        }),
    }
}

fn group_ids(attrs: &Attrs) -> Result<Vec<uuid::Uuid>, ProviderError> {
    attrs
        .string_list(GROUP_IDS)?
        .unwrap_or_default()
        .iter()
        .map(|id| uuid(id, "group"))
        .collect()
}

fn assigned_groups<T: Transport>(
    provider: &SakuraProvider<T>,
    user: &uuid::Uuid,
) -> Result<Vec<uuid::Uuid>, ApiError> {
    Ok(provider
        .apigw()
        .get_user_group(user)?
        .apigw
        .groups
        .iter()
        .filter(|g| g.is_assigned)
        .map(|g| g.id)
        .collect())
}

fn observe_user<T: Transport>(
    provider: &SakuraProvider<T>,
    identifier: &AppliedIdentifier,
) -> Result<Option<BTreeMap<String, Value>>, ProviderError> {
    let kind = Kind::User;
    let user_id = uuid(identifier.as_str(), "user")?;
    let user = match provider.apigw().get_user(&user_id) {
        Ok(r) => match r.apigw.user {
            Some(user) => user,
            None => return Ok(None),
        },
        Err(e) if e.is_not_found() => return Ok(None),
        Err(e) => return Err(error(kind, &e)),
    };
    let json =
        serde_json::to_value(&user).map_err(|e| invalid(format!("cannot read the user: {e}")))?;
    let mut map = observed(&user, &["name", "tags"])?;
    map.insert("user_id".into(), string(user_id.to_string()));
    if let Some(created) = user.created_at {
        map.insert("created_at".into(), string(created.to_rfc3339()));
    }
    if let Some(custom_id) = json
        .get("customID")
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty())
    {
        map.insert("custom_id".into(), string(custom_id));
    }
    if let Some(restriction) = json.get("ipRestrictionConfig").filter(|v| v.is_object()) {
        map.insert(
            "ip_restriction".into(),
            observed_ip_restriction(restriction)?,
        );
    }
    let groups = assigned_groups(provider, &user_id).map_err(|e| error(kind, &e))?;
    if !groups.is_empty() {
        map.insert(
            GROUP_IDS.into(),
            Value::List(groups.iter().map(|g| string(g.to_string())).collect()),
        );
    }
    let authentication = provider
        .apigw()
        .get_user_authentication(&user_id)
        .map_err(|e| error(kind, &e))?
        .apigw
        .user_authentication;
    if let Some(authentication) = authentication
        && let Some(observed) = observed_authentication(&authentication)?
    {
        map.insert(AUTHENTICATION.into(), observed);
    }
    Ok(Some(map))
}

fn create_user<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::User;
    let built = (|| {
        let name = attrs.required_string("name")?;
        let body = request(kind.resource_type(), Json::Object(user_body(attrs)?))?;
        let groups = group_ids(attrs)?;
        let authentication = attrs
            .json(AUTHENTICATION)
            .map(authentication_body)
            .transpose()?;
        Ok((name, body, groups, authentication))
    })();
    let (name, body, groups, authentication) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let result = provider.apigw().add_user(&body);
    let created = match &result {
        Ok(r) => r.apigw.user.as_ref().and_then(|u| {
            serde_json::to_value(u).ok().and_then(|v| {
                v.get("id")?
                    .as_str()
                    .and_then(|s| uuid::Uuid::parse_str(s).ok())
            })
        }),
        Err(e) if e.outcome_unknown() => provider.apigw().get_users().ok().and_then(|r| {
            let mut named = r
                .apigw
                .users
                .iter()
                .filter(|u| u.name.as_str() == name)
                .filter_map(|u| u.id);
            match (named.next(), named.next()) {
                (Some(one), None) => Some(one),
                _ => None,
            }
        }),
        Err(e) => return Err(attempt.not_created(error(kind, e))),
    };
    let result = match (result, created) {
        (Ok(_), Some(user)) => {
            put_groups(provider, &user, &[], &groups).and_then(|()| match authentication {
                Some(body) => put_authentication(provider, &user, body),
                None => Ok(()),
            })
        }
        (result, _) => result.map(|_| ()),
    };
    match (created, result) {
        (Some(user), result) => match applied(user.to_string()) {
            Ok(identifier) => finish(provider, kind, id, identifier, result, attempt),
            Err(e) => Err(attempt.not_created(e)),
        },
        (None, Err(e)) => Err(attempt.not_created(uncertain(kind, &name, &e))),
        (None, Ok(())) => Err(attempt.not_created(invalid("the created user has no ID"))),
    }
}

fn update_user<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request_: &UpdateRequest,
    attrs: &Attrs,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    let kind = Kind::User;
    let user = uuid(identifier.as_str(), "user")?;
    let changed = |key: &str| request_.patch.ops.iter().any(|op| op.key() == key);
    // Check every request before the first call.
    let body: Option<crate::apigw::types::UserDetail> =
        if USER_FIELDS.iter().any(|key| changed(key)) {
            Some(request(
                kind.resource_type(),
                Json::Object(user_body(attrs)?),
            )?)
        } else {
            None
        };
    let groups = changed(GROUP_IDS).then(|| group_ids(attrs)).transpose()?;
    let authentication = match request_
        .patch
        .ops
        .iter()
        .find(|op| op.key() == AUTHENTICATION)
    {
        None => None,
        Some(op) => match op.sent_value() {
            None => {
                return Err(invalid(
                    "credentials cannot be removed from an API Gateway user; replace the user \
                     instead",
                ));
            }
            Some(sent) => {
                let sent = serde_json::to_value(sent)
                    .map_err(|e| invalid(format!("authentication is not representable: {e}")))?;
                let before = Attrs::persisted(&request_.from.attributes)?;
                if let Some(Json::Object(before)) = before.json(AUTHENTICATION) {
                    for key in before.keys() {
                        if sent.get(key).is_none_or(Json::is_null) {
                            return Err(invalid(format!(
                                "authentication.{key} cannot be removed from an API Gateway \
                                 user; replace the user instead"
                            )));
                        }
                    }
                }
                Some(authentication_body(&sent)?)
            }
        },
    };
    let fail = |e: ApiError| error(kind, &e);
    if let Some(body) = body {
        provider.apigw().update_user(&user, &body).map_err(fail)?;
    }
    if let Some(groups) = groups {
        let current = assigned_groups(provider, &user).map_err(fail)?;
        put_groups(provider, &user, &current, &groups).map_err(fail)?;
    }
    if let Some(body) = authentication {
        put_authentication(provider, &user, body).map_err(fail)?;
    }
    let attributes = observe_user(provider, identifier)?
        .ok_or_else(|| invalid(format!("user {} no longer exists", identifier.as_str())))?;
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
        Kind::Group => {
            let group = uuid(identifier.as_str(), "group")?;
            match provider.apigw().get_group(&group) {
                Ok(r) => r.apigw.group.as_ref().map(group_attributes).transpose(),
                Err(e) if e.is_not_found() => Ok(None),
                Err(e) => Err(error(kind, &e)),
            }
        }
        Kind::User => observe_user(provider, identifier),
        Kind::Oidc => {
            let oidc = uuid(identifier.as_str(), "OIDC settings")?;
            match provider.apigw().get_oidc_by_id(&oidc) {
                Ok(r) => r.apigw.oidc.as_ref().map(oidc_attributes).transpose(),
                Err(e) if e.is_not_found() => Ok(None),
                Err(e) => Err(error(kind, &e)),
            }
        }
        Kind::Domain => {
            let domain = uuid(identifier.as_str(), "domain")?;
            let domains = provider
                .apigw()
                .get_domains()
                .map_err(|e| error(kind, &e))?;
            domains
                .apigw
                .domains
                .iter()
                .find(|d| d.id == Some(domain))
                .map(domain_attributes)
                .transpose()
        }
        Kind::Cert => {
            let cert = uuid(identifier.as_str(), "certificate")?;
            let certs = provider
                .apigw()
                .get_certificates()
                .map_err(|e| error(kind, &e))?;
            certs
                .apigw
                .certificates
                .iter()
                .find(|c| c.id == Some(cert))
                .map(cert_attributes)
                .transpose()
        }
        Kind::Route => {
            let (service, route) = route_ids(identifier)?;
            let mut map = match provider.apigw().get_route(&service, &route) {
                Ok(r) => match r.apigw.route.as_ref() {
                    Some(r) => route_attributes(&service, r)?,
                    None => return Ok(None),
                },
                Err(e) if e.is_not_found() => return Ok(None),
                Err(e) => return Err(error(kind, &e)),
            };
            let authorization = match provider.apigw().get_route_authorization(&service, &route) {
                Ok(r) => r.apigw.route_authorization,
                Err(e) if e.is_not_found() => return Ok(None),
                Err(e) => return Err(error(kind, &e)),
            };
            let ids: Vec<Value> = authorization
                .iter()
                .flat_map(|a| a.groups.iter())
                .filter(|g| g.enabled != Some(false))
                .filter_map(|g| g.id.map(|id| string(id.to_string())))
                .collect();
            if !ids.is_empty() {
                map.insert(AUTHORIZED_GROUPS.into(), Value::List(ids));
            }
            match observed_transformations(provider, &service, &route, &mut map) {
                Ok(()) => {}
                Err(e) if e.is_not_found() => return Ok(None),
                Err(e) => return Err(error(kind, &e)),
            }
            Ok(Some(map))
        }
    }
}

// -- Domain and certificate -------------------------------------------------------------

fn domain_attributes(
    domain: &crate::apigw::types::Domain,
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let mut map = BTreeMap::new();
    map.insert("domain_name".into(), string(domain.domain_name.as_str()));
    if let Some(id) = domain.id {
        map.insert("domain_id".into(), string(id.to_string()));
    }
    if let Some(cert) = domain.certificate_id {
        map.insert("certificate_id".into(), string(cert.to_string()));
    }
    if let Some(name) = domain.certificate_name.as_deref().filter(|n| !n.is_empty()) {
        map.insert("certificate_name".into(), string(name));
    }
    if let Some(created) = domain.created_at {
        map.insert("created_at".into(), string(created.to_rfc3339()));
    }
    Ok(map)
}

fn domain_put_body(attrs: &Attrs) -> Result<Json, ProviderError> {
    let mut body = Map::new();
    if let Some(cert) = attrs.string("certificate_id")? {
        body.insert("certificateId".into(), json!(cert));
    }
    Ok(Json::Object(body))
}

fn create_domain<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::Domain;
    let built = (|| {
        let name = attrs.required_string("domain_name")?;
        let mut body = match domain_put_body(attrs)? {
            Json::Object(body) => body,
            _ => Map::new(),
        };
        body.insert("domainName".into(), json!(name));
        let body: crate::apigw::types::Domain = request(kind.resource_type(), Json::Object(body))?;
        Ok((name, body))
    })();
    let (name, body) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let result = provider.apigw().add_domain(&body);
    let created = match &result {
        Ok(r) => r.apigw.domain.as_ref().and_then(|d| d.id),
        Err(e) if e.outcome_unknown() => provider.apigw().get_domains().ok().and_then(|r| {
            r.apigw
                .domains
                .iter()
                .find(|d| d.domain_name.as_str() == name)
                .and_then(|d| d.id)
        }),
        Err(e) => return Err(attempt.not_created(error(kind, e))),
    };
    match (created, result.map(|_| ())) {
        (Some(domain), result) => match applied(domain.to_string()) {
            Ok(identifier) => finish(provider, kind, id, identifier, result, attempt),
            Err(e) => Err(attempt.not_created(e)),
        },
        (None, Err(e)) => Err(attempt.not_created(uncertain(kind, &name, &e))),
        (None, Ok(())) => Err(attempt.not_created(invalid("the created domain has no ID"))),
    }
}

fn cert_attributes(
    cert: &crate::apigw::types::GetCertificatesCertificatesItem,
) -> Result<BTreeMap<String, Value>, ProviderError> {
    let mut map = BTreeMap::new();
    if let Some(name) = &cert.name {
        map.insert("name".into(), string(name.as_str()));
    }
    if let Some(id) = cert.id {
        map.insert("certificate_id".into(), string(id.to_string()));
    }
    // The PEM material is write-only: a pair is reported as an empty
    // block, with its expiry beside it.
    for (key, details) in [("rsa", &cert.rsa), ("ecdsa", &cert.ecdsa)] {
        if let Some(details) = details {
            map.insert(key.into(), Value::Map(BTreeMap::new()));
            if let Some(expired) = details.expired_at {
                map.insert(format!("{key}_expired_at"), string(expired.to_rfc3339()));
            }
        }
    }
    if let Some(created) = cert.created_at {
        map.insert("created_at".into(), string(created.to_rfc3339()));
    }
    Ok(map)
}

/// A certificate pair as Carina sent it (write-only values in plain text).
fn cert_pair(kind: &str, pair: &Json) -> Result<Json, ProviderError> {
    let field = |key: &str| {
        pair.get(key)
            .filter(|v| v.is_string())
            .cloned()
            .ok_or_else(|| invalid(format!("{kind}: {key} is required")))
    };
    Ok(json!({ "cert": field("cert")?, "key": field("key")? }))
}

fn create_cert<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::Cert;
    let built = (|| {
        let name = attrs.required_string("name")?;
        let mut body = Map::new();
        body.insert("name".into(), json!(name));
        for key in CERT_KINDS {
            if let Some(pair) = attrs.json(key) {
                body.insert(key.into(), cert_pair(key, pair)?);
            }
        }
        if !CERT_KINDS.iter().any(|key| body.contains_key(*key)) {
            return Err(invalid("a certificate needs rsa, ecdsa or both"));
        }
        let body: crate::apigw::types::Certificate =
            request(kind.resource_type(), Json::Object(body))?;
        Ok((name, body))
    })();
    let (name, body) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let result = provider.apigw().add_certificate(&body);
    let created = match &result {
        Ok(r) => r.apigw.certificate.as_ref().and_then(|c| c.id),
        Err(e) if e.outcome_unknown() => provider.apigw().get_certificates().ok().and_then(|r| {
            r.apigw
                .certificates
                .iter()
                .find(|c| c.name.as_ref().is_some_and(|n| n.as_str() == name))
                .and_then(|c| c.id)
        }),
        Err(e) => return Err(attempt.not_created(error(kind, e))),
    };
    match (created, result.map(|_| ())) {
        (Some(cert), result) => match applied(cert.to_string()) {
            Ok(identifier) => finish(provider, kind, id, identifier, result, attempt),
            Err(e) => Err(attempt.not_created(e)),
        },
        (None, Err(e)) => Err(attempt.not_created(uncertain(kind, &name, &e))),
        (None, Ok(())) => Err(attempt.not_created(invalid("the created certificate has no ID"))),
    }
}

/// The `PUT` body for changed certificate pairs. Their PEM material is
/// only in the patch: the state holds hashes.
fn cert_update_body(
    request_: &UpdateRequest,
    attrs: &Attrs,
) -> Result<crate::apigw::types::Certificate, ProviderError> {
    let mut body = Map::new();
    body.insert("name".into(), json!(attrs.required_string("name")?));
    for op in &request_.patch.ops {
        let key = op.key();
        let Some(sent) = op.sent_value() else {
            return Err(invalid(format!(
                "the {key} pair cannot be removed from an API Gateway certificate; replace the \
                 certificate instead"
            )));
        };
        let sent = serde_json::to_value(sent)
            .map_err(|e| invalid(format!("{key} is not representable: {e}")))?;
        body.insert(key.to_string(), cert_pair(key, &sent)?);
    }
    request(APIGW_CERT, Json::Object(body))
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
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let attrs = match Attrs::desired(&request_.resource.attributes) {
        Ok(attrs) => attrs,
        Err(e) => return Err(attempt.not_created(e)),
    };
    match kind {
        Kind::Subscription => create_subscription(provider, id, &attrs, attempt),
        Kind::Service => create_service(provider, id, &attrs, attempt),
        Kind::Route => create_route(provider, id, &attrs, attempt),
        Kind::Group => create_group(provider, id, &attrs, attempt),
        Kind::Oidc => create_oidc(provider, id, &attrs, attempt),
        Kind::User => create_user(provider, id, &attrs, attempt),
        Kind::Domain => create_domain(provider, id, &attrs, attempt),
        Kind::Cert => create_cert(provider, id, &attrs, attempt),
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
                request(kind.resource_type(), Json::Object(service_body(&attrs)?))?;
            provider.apigw().update_service(&service, &body)
        }
        Kind::Route => {
            let (service, route) = route_ids(identifier)?;
            let body: RouteDetail =
                request(kind.resource_type(), Json::Object(route_body(&attrs)?))?;
            let authorized = authorized_groups(&attrs)?;
            let changed = |key: &str| request_.patch.ops.iter().any(|op| op.key() == key);
            let separate = [
                AUTHORIZED_GROUPS,
                REQUEST_TRANSFORMATION,
                RESPONSE_TRANSFORMATION,
            ];
            let route_changed = request_
                .patch
                .ops
                .iter()
                .any(|op| !separate.contains(&op.key()));
            let mut result = Ok(());
            if route_changed {
                result = provider.apigw().update_route(&service, &route, &body);
            }
            if result.is_ok() && changed(AUTHORIZED_GROUPS) {
                result = put_authorization(provider, &service, &route, &authorized);
            }
            for key in [REQUEST_TRANSFORMATION, RESPONSE_TRANSFORMATION] {
                if result.is_ok() && changed(key) {
                    result = put_transformation(provider, &service, &route, key, &attrs);
                }
            }
            result
        }
        Kind::Group => {
            let group = uuid(identifier.as_str(), "group")?;
            let body = request(kind.resource_type(), Json::Object(group_body(&attrs)))?;
            provider.apigw().update_group(&group, &body)
        }
        Kind::User => return update_user(provider, id, identifier, &request_, &attrs),
        Kind::Domain => {
            let domain = uuid(identifier.as_str(), "domain")?;
            let body = request(kind.resource_type(), domain_put_body(&attrs)?)?;
            provider.apigw().update_domain(&domain, &body)
        }
        Kind::Cert => {
            let cert = uuid(identifier.as_str(), "certificate")?;
            let body = cert_update_body(&request_, &attrs)?;
            provider.apigw().update_certificate(&cert, &body)
        }
        Kind::Oidc => {
            let oidc = uuid(identifier.as_str(), "OIDC settings")?;
            let body = oidc_body(&attrs, sent_client_secret(&request_)?);
            let body = request(kind.resource_type(), Json::Object(body))?;
            provider.apigw().update_oidc(&oidc, &body)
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
        Kind::Group => provider
            .apigw()
            .delete_group(&uuid(identifier.as_str(), "group")?),
        Kind::User => provider
            .apigw()
            .delete_user(&uuid(identifier.as_str(), "user")?),
        Kind::Domain => provider
            .apigw()
            .delete_domain(&uuid(identifier.as_str(), "domain")?),
        Kind::Cert => provider
            .apigw()
            .delete_certificate(&uuid(identifier.as_str(), "certificate")?),
        Kind::Oidc => provider
            .apigw()
            .delete_oidc(&uuid(identifier.as_str(), "OIDC settings")?),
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
