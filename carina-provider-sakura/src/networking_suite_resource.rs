//! Networking Suite resources: `sakura.networking_suite.SubnetGroup`,
//! `.Subnet` and `.Address`.
//!
//! Lifecycle:
//!
//! - **Identifier**: the ID at the end of the resource's SRN
//!   (`srnv1:sakura-<location>:<type>:<id>`); the paths take it.
//! - **Create**: `POST`. The address range, region or zone, and parent
//!   are create-only.
//! - **Update**: `PUT` with the name and description (subnet groups and
//!   subnets). Addresses cannot be updated.
//! - **Delete**: `DELETE`; an already deleted item counts as deleted.
//! - **Uncertain create**: never adopted (names need not be unique;
//!   addresses have none). The error says what to check.
//! - Not managed: interface connections (they attach IaaS server NICs,
//!   ADR 0011, and the API has no `GET` for them).

use crate::SakuraProvider;
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::openapi_runtime::ApiError;
use crate::schema::{
    NETWORKING_SUITE_ADDRESS, NETWORKING_SUITE_SUBNET, NETWORKING_SUITE_SUBNET_GROUP,
};
use crate::transport::Transport;
use carina_plugin_sdk::protocol::types::Observation;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde::Serialize;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// Which Networking Suite resource a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    SubnetGroup,
    Subnet,
    Address,
}

impl Kind {
    pub(crate) fn of(resource_type: &str) -> Option<Self> {
        match resource_type {
            NETWORKING_SUITE_SUBNET_GROUP => Some(Self::SubnetGroup),
            NETWORKING_SUITE_SUBNET => Some(Self::Subnet),
            NETWORKING_SUITE_ADDRESS => Some(Self::Address),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::SubnetGroup => NETWORKING_SUITE_SUBNET_GROUP,
            Self::Subnet => NETWORKING_SUITE_SUBNET,
            Self::Address => NETWORKING_SUITE_ADDRESS,
        }
    }

    fn updatable(self) -> Vec<&'static str> {
        match self {
            Self::SubnetGroup | Self::Subnet => vec!["name", "description"],
            Self::Address => vec![],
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

/// The ID at the end of an SRN.
fn srn_id(srn: &str) -> Option<String> {
    srn.rsplit(':')
        .next()
        .filter(|id| !id.is_empty() && *id != srn)
        .map(str::to_string)
}

fn text(json: &Json, key: &str) -> Option<Value> {
    json.get(key)
        .and_then(Json::as_str)
        .filter(|s| !s.is_empty())
        .map(string)
}

fn code(json: &Json, key: &str) -> Option<Value> {
    json.get(key).and_then(|o| text(o, "Code"))
}

fn srn_ref(json: &Json, key: &str) -> Option<Value> {
    json.get(key).and_then(|o| text(o, "SRN"))
}

/// The response object as attributes.
fn attributes(kind: Kind, json: &Json) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    let mut put = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            map.insert(key.to_string(), value);
        }
    };
    put("srn", text(json, "SRN"));
    match kind {
        Kind::SubnetGroup | Kind::Subnet => {
            put("name", text(json, "Name"));
            put("description", text(json, "Description"));
            put(
                "ipv4_address_range_cidr",
                text(json, "IPv4AddressRangeCIDR"),
            );
            if kind == Kind::SubnetGroup {
                put("region", code(json, "Region"));
            } else {
                put("zone", code(json, "Zone"));
                put("subnet_group_srn", srn_ref(json, "SubnetGroup"));
            }
        }
        Kind::Address => {
            put("subnet_srn", srn_ref(json, "Subnet"));
            put("address_type", text(json, "AddressType"));
            put("ip_version", text(json, "IPVersion"));
            put("ip_address", text(json, "IPAddress"));
        }
    }
    map
}

fn observe<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    identifier: &AppliedIdentifier,
) -> Result<Option<BTreeMap<String, Value>>, ProviderError> {
    let api = provider.networking_suite();
    let id = identifier.as_str().to_string();
    let result = match kind {
        Kind::SubnetGroup => api.read_subnet_group(&id).map(|r| to_json(&r.subnet_group)),
        Kind::Subnet => api.read_subnet(&id).map(|r| to_json(&r.subnet)),
        Kind::Address => api.read_address(&id).map(|r| to_json(&r.address)),
    };
    match result {
        Ok(json) => json.map(|json| Some(attributes(kind, &json))),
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

fn create_body(kind: Kind, attrs: &Attrs) -> Result<Json, ProviderError> {
    Ok(match kind {
        Kind::SubnetGroup => json!({
            "Name": attrs.required_string("name")?,
            "Description": attrs.string("description")?.unwrap_or_default(),
            "IPv4AddressRangeCIDR": attrs.required_string("ipv4_address_range_cidr")?,
            "Region": { "Code": attrs.required_string("region")? },
        }),
        Kind::Subnet => json!({
            "Name": attrs.required_string("name")?,
            "Description": attrs.string("description")?.unwrap_or_default(),
            "IPv4AddressRangeCIDR": attrs.required_string("ipv4_address_range_cidr")?,
            "Zone": { "Code": attrs.required_string("zone")? },
            "SubnetGroup": { "SRN": attrs.required_string("subnet_group_srn")? },
        }),
        Kind::Address => {
            let mut body = json!({
                "AddressType": attrs
                    .string("address_type")?
                    .unwrap_or_else(|| "SERVICE_ENDPOINT_GATEWAY_ADDRESS".into()),
                "IPVersion": attrs.string("ip_version")?.unwrap_or_else(|| "IPv4".into()),
                "Subnet": { "SRN": attrs.required_string("subnet_srn")? },
            });
            if let Some(ip) = attrs.string("ip_address")? {
                body["IPAddress"] = json!(ip);
            }
            body
        }
    })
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
    let api = provider.networking_suite();
    let rt = kind.resource_type();
    let sent = (|| -> Result<Result<Json, ApiError>, ProviderError> {
        let body = create_body(kind, &attrs)?;
        Ok(match kind {
            Kind::SubnetGroup => api
                .create_subnet_group(&request(rt, body)?)
                .map(|r| to_json(&r.subnet_group).unwrap_or_default()),
            Kind::Subnet => api
                .create_subnet(&request(rt, body)?)
                .map(|r| to_json(&r.subnet).unwrap_or_default()),
            Kind::Address => api
                .create_address(&request(rt, body)?)
                .map(|r| to_json(&r.address).unwrap_or_default()),
        })
    })();
    let created = match sent {
        Err(e) => return Err(attempt.not_created(e)),
        Ok(Err(e)) if e.outcome_unknown() => return Err(attempt.not_created(uncertain(kind, &e))),
        Ok(Err(e)) => return Err(attempt.not_created(error(kind, &e))),
        Ok(Ok(created)) => created,
    };
    let identifier = match created
        .get("SRN")
        .and_then(Json::as_str)
        .and_then(srn_id)
        .map(AppliedIdentifier::new)
    {
        Some(Ok(identifier)) => identifier,
        _ => return Err(attempt.not_created(invalid("the created item has no SRN"))),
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
    let api = provider.networking_suite();
    let rt = kind.resource_type();
    let body = json!({
        "Name": attrs.required_string("name")?,
        "Description": attrs.string("description")?.unwrap_or_default(),
    });
    let target = identifier.as_str().to_string();
    let result = match kind {
        Kind::SubnetGroup => api
            .update_subnet_group(&target, &request(rt, body)?)
            .map(|_| ()),
        Kind::Subnet => api.update_subnet(&target, &request(rt, body)?).map(|_| ()),
        Kind::Address => {
            return Err(invalid(format!("{rt} cannot be updated in place")));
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
    let api = provider.networking_suite();
    let target = identifier.as_str().to_string();
    let result = match kind {
        Kind::SubnetGroup => api.delete_subnet_group(&target),
        Kind::Subnet => api.delete_subnet(&target),
        Kind::Address => api.delete_address(&target),
    };
    match result {
        Ok(()) => Ok(DeleteOutcome::Deleted),
        Err(e) if e.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(e) => Err(error(kind, &e)),
    }
}

#[cfg(test)]
mod tests {
    use super::srn_id;

    #[test]
    fn srn_ids() {
        assert_eq!(
            srn_id("srnv1:sakura-is1:subnet-group:123").as_deref(),
            Some("123")
        );
        assert_eq!(srn_id("123"), None);
    }
}
