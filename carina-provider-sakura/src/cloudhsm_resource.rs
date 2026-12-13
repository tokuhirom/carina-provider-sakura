//! CloudHSM resources: `sakura.cloudhsm.CloudHSM`, `.Client`, `.License`
//! and `.Peer`.
//!
//! Lifecycle:
//!
//! - **Identifier**: the CloudHSM's or license's resource ID;
//!   `<cloudhsm_id>/<client_id>` for a client and
//!   `<cloudhsm_id>/<router_id>` for a peer.
//! - **Create**: `POST`. A peer's create returns no body; it is found in
//!   the peer list by its router ID.
//! - **Update**: `PUT` with every field (CloudHSMs and licenses); a
//!   client's name. Peers cannot be updated.
//! - **Delete**: `DELETE`; an already deleted item counts as deleted.
//! - **Uncertain create**: never adopted (names need not be unique),
//!   except a peer, which is found by its router ID.
//! - Not read back: the local router's pairing secret (server-generated;
//!   provider-populated values are plaintext in state) and a peer's
//!   secret key (write-only).

use crate::SakuraProvider;
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::openapi_runtime::ApiError;
use crate::schema::{CLOUDHSM_CLIENT, CLOUDHSM_CLOUDHSM, CLOUDHSM_LICENSE, CLOUDHSM_PEER};
use crate::transport::Transport;
use carina_plugin_sdk::protocol::types::Observation;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde::Serialize;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;

/// Which CloudHSM resource a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    CloudHsm,
    Client,
    License,
    Peer,
}

/// The license service class, the only one the API offers.
pub(crate) const LICENSE_CLASS: &str = "cloud/cloudhsm/license/l7";

impl Kind {
    pub(crate) fn of(resource_type: &str) -> Option<Self> {
        match resource_type {
            CLOUDHSM_CLOUDHSM => Some(Self::CloudHsm),
            CLOUDHSM_CLIENT => Some(Self::Client),
            CLOUDHSM_LICENSE => Some(Self::License),
            CLOUDHSM_PEER => Some(Self::Peer),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::CloudHsm => CLOUDHSM_CLOUDHSM,
            Self::Client => CLOUDHSM_CLIENT,
            Self::License => CLOUDHSM_LICENSE,
            Self::Peer => CLOUDHSM_PEER,
        }
    }

    fn updatable(self) -> Vec<&'static str> {
        match self {
            Self::CloudHsm => vec![
                "name",
                "description",
                "tags",
                "ipv4_network_address",
                "ipv4_prefix_length",
            ],
            Self::Client => vec!["name"],
            Self::License => vec!["name", "description", "tags"],
            Self::Peer => vec![],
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

fn text(json: &Json, key: &str) -> Option<Value> {
    json.get(key)
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty())
        .map(string)
}

/// `<parent>/<child>`.
fn child_ids(identifier: &AppliedIdentifier) -> Result<(String, String), ProviderError> {
    identifier
        .as_str()
        .split_once('/')
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .ok_or_else(|| {
            invalid(format!(
                "{:?} is not <cloudhsm_id>/<id>",
                identifier.as_str()
            ))
        })
}

fn tags(json: &Json) -> Option<Value> {
    let tags: Vec<Value> = json
        .get("Tags")
        .and_then(Json::as_array)?
        .iter()
        .filter_map(Json::as_str)
        .map(string)
        .collect();
    (!tags.is_empty()).then_some(Value::List(tags))
}

fn put(map: &mut BTreeMap<String, Value>, key: &str, value: Option<Value>) {
    if let Some(value) = value {
        map.insert(key.to_string(), value);
    }
}

fn cloudhsm_attributes(json: &Json) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    put(&mut map, "name", text(json, "Name"));
    put(&mut map, "description", text(json, "Description"));
    put(&mut map, "tags", tags(json));
    put(
        &mut map,
        "ipv4_network_address",
        text(json, "IPv4NetworkAddress"),
    );
    put(
        &mut map,
        "ipv4_prefix_length",
        json.get("IPv4PrefixLength")
            .and_then(Json::as_i64)
            .map(Value::Int),
    );
    put(&mut map, "cloudhsm_id", text(json, "ID"));
    put(&mut map, "ipv4_address", text(json, "IPv4Address"));
    put(&mut map, "availability", text(json, "Availability"));
    put(&mut map, "created_at", text(json, "CreatedAt"));
    // The router ID only: its pairing secret is server-generated.
    put(
        &mut map,
        "local_router_id",
        json.get("LocalRouter").and_then(|r| text(r, "ResourceID")),
    );
    if let Some(initial) = json.get("InitialData").filter(|v| v.is_object()) {
        put(&mut map, "partition_name", text(initial, "PartitionName"));
        put(&mut map, "partition_id", text(initial, "PartitionID"));
        put(&mut map, "server_certificate", text(initial, "Certificate"));
    }
    map
}

fn client_attributes(cloudhsm: &str, json: &Json) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    map.insert("cloudhsm_id".into(), string(cloudhsm));
    put(&mut map, "name", text(json, "Name"));
    put(&mut map, "certificate", text(json, "Certificate"));
    put(&mut map, "client_id", text(json, "ID"));
    put(&mut map, "availability", text(json, "Availability"));
    map
}

fn license_attributes(json: &Json) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    put(&mut map, "name", text(json, "Name"));
    put(&mut map, "description", text(json, "Description"));
    put(&mut map, "tags", tags(json));
    put(&mut map, "service_class", text(json, "ServiceClass"));
    put(&mut map, "license_id", text(json, "ID"));
    put(&mut map, "created_at", text(json, "CreatedAt"));
    map
}

fn peer_attributes(
    cloudhsm: &str,
    peer: &crate::cloudhsm::types::CloudHsmPeer,
) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    map.insert("cloudhsm_id".into(), string(cloudhsm));
    map.insert("router_id".into(), string(peer.id.clone()));
    if let Some(enabled) = peer.enabled {
        map.insert("enabled".into(), Value::Bool(enabled));
    }
    map
}

fn observe<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    identifier: &AppliedIdentifier,
) -> Result<Option<BTreeMap<String, Value>>, ProviderError> {
    let api = provider.cloudhsm();
    let result = match kind {
        Kind::CloudHsm => api
            .read_cloud_hsm(&identifier.as_str().to_string())
            .map(|r| to_json(&r.cloud_hsm).map(|j| cloudhsm_attributes(&j))),
        Kind::License => api
            .read_cloud_hsm_license(&identifier.as_str().to_string())
            .map(|r| to_json(&r.license).map(|j| license_attributes(&j))),
        Kind::Client => {
            let (cloudhsm, client) = child_ids(identifier)?;
            api.read_cloud_hsm_client(&cloudhsm, &client)
                .map(|r| to_json(&r.client).map(|j| client_attributes(&cloudhsm, &j)))
        }
        Kind::Peer => {
            let (cloudhsm, router) = child_ids(identifier)?;
            return match api.list_cloud_hsm_peers(&cloudhsm) {
                Ok(r) => Ok(r
                    .peers
                    .iter()
                    .find(|p| p.id == router)
                    .map(|p| peer_attributes(&cloudhsm, p))),
                Err(e) if e.is_not_found() => Ok(None),
                Err(e) => Err(error(kind, &e)),
            };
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

fn named_body(attrs: &Attrs, with_tags: bool) -> Result<Map<String, Json>, ProviderError> {
    let mut body = Map::new();
    body.insert("Name".into(), json!(attrs.required_string("name")?));
    body.insert(
        "Description".into(),
        json!(attrs.string("description")?.unwrap_or_default()),
    );
    if with_tags {
        body.insert(
            "Tags".into(),
            json!(attrs.string_list("tags")?.unwrap_or_default()),
        );
    }
    Ok(body)
}

fn cloudhsm_body(attrs: &Attrs) -> Result<Json, ProviderError> {
    let mut body = named_body(attrs, true)?;
    body.insert(
        "IPv4NetworkAddress".into(),
        json!(attrs.required_string("ipv4_network_address")?),
    );
    body.insert(
        "IPv4PrefixLength".into(),
        json!(
            attrs
                .int("ipv4_prefix_length")?
                .ok_or_else(|| invalid("ipv4_prefix_length is required"))?
        ),
    );
    Ok(json!({ "CloudHSM": body }))
}

fn license_body(attrs: &Attrs, create: bool) -> Result<Json, ProviderError> {
    let mut body = named_body(attrs, true)?;
    if create {
        body.insert(
            "ServiceClass".into(),
            json!(
                attrs
                    .string("service_class")?
                    .unwrap_or_else(|| LICENSE_CLASS.into())
            ),
        );
    }
    Ok(json!({ "License": body }))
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
    let api = provider.cloudhsm();
    let rt = kind.resource_type();
    let sent = (|| -> Result<Result<String, ApiError>, ProviderError> {
        Ok(match kind {
            Kind::CloudHsm => api
                .create_cloud_hsm(&request(rt, cloudhsm_body(&attrs)?)?)
                .map(|r| r.cloud_hsm.id.unwrap_or_default()),
            Kind::License => api
                .create_cloud_hsm_license(&request(rt, license_body(&attrs, true)?)?)
                .map(|r| r.license.id.unwrap_or_default()),
            Kind::Client => {
                let cloudhsm = attrs.required_string("cloudhsm_id")?;
                let body = json!({ "Client": {
                    "Name": attrs.required_string("name")?,
                    "Certificate": attrs.required_string("certificate")?,
                }});
                api.create_cloud_hsm_client(&cloudhsm, &request(rt, body)?)
                    .map(|r| {
                        let client = r.client.id.unwrap_or_default();
                        if client.is_empty() {
                            client
                        } else {
                            format!("{cloudhsm}/{client}")
                        }
                    })
            }
            Kind::Peer => {
                let cloudhsm = attrs.required_string("cloudhsm_id")?;
                let router = attrs.required_string("router_id")?;
                let body = json!({ "Peer": {
                    "ID": router,
                    "SecretKey": attrs.required_string("secret_key")?,
                }});
                let identifier = format!("{cloudhsm}/{router}");
                match api.create_cloud_hsm_peer(&cloudhsm, &request(rt, body)?) {
                    Ok(()) => Ok(identifier),
                    // The router ID names the peer, so an uncertain create
                    // can be checked in the peer list.
                    Err(e) if e.outcome_unknown() => {
                        let found = AppliedIdentifier::new(identifier.clone())
                            .ok()
                            .and_then(|i| observe(provider, kind, &i).ok().flatten())
                            .is_some();
                        if found { Ok(identifier) } else { Err(e) }
                    }
                    Err(e) => Err(e),
                }
            }
        })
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
    let cause = || {
        invalid(format!(
            "{} was created but could not be read back",
            issued.identifier().as_str()
        ))
    };
    match observe(provider, kind, issued.identifier()) {
        Ok(Some(attributes)) => Ok(issued.succeeded(attributes)),
        Ok(None) => {
            let cause = cause();
            let observation = Observation::Read(ReadOutcome::NotFound { id: id.clone() });
            Err(issued.identifier_reported(observation, cause))
        }
        Err(error) => {
            let cause = cause();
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
    let api = provider.cloudhsm();
    let rt = kind.resource_type();
    let target = identifier.as_str().to_string();
    let result = match kind {
        Kind::CloudHsm => api
            .update_cloud_hsm(&target, &request(rt, cloudhsm_body(&attrs)?)?)
            .map(|_| ()),
        Kind::License => api
            .update_cloud_hsm_license(&target, &request(rt, license_body(&attrs, false)?)?)
            .map(|_| ()),
        Kind::Client => {
            let (cloudhsm, client) = child_ids(identifier)?;
            let body = json!({ "Client": { "Name": attrs.required_string("name")? } });
            api.update_cloud_hsm_client(&cloudhsm, &client, &request(rt, body)?)
                .map(|_| ())
        }
        Kind::Peer => return Err(invalid(format!("{rt} cannot be updated in place"))),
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
    let api = provider.cloudhsm();
    let target = identifier.as_str().to_string();
    let result = match kind {
        Kind::CloudHsm => api.delete_cloud_hsm(&target),
        Kind::License => api.delete_cloud_hsm_license(&target),
        Kind::Client => {
            let (cloudhsm, client) = child_ids(identifier)?;
            api.delete_cloud_hsm_client(&cloudhsm, &client)
        }
        Kind::Peer => {
            let (cloudhsm, router) = child_ids(identifier)?;
            api.delete_cloud_hsm_peer(&router, &cloudhsm)
        }
    };
    match result {
        Ok(()) => Ok(DeleteOutcome::Deleted),
        Err(e) if e.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(e) => Err(error(kind, &e)),
    }
}
