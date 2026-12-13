//! IAM policies: `sakura.iam.Policy` (the IAM policy of a project, a
//! folder or the organization) and `sakura.iam.OrganizationIdPolicy`
//! (the organization's ID policy).
//!
//! A policy is one document of role bindings that the API reads and
//! replaces as a whole (`GET` / `PUT .../iam-policy`). It always exists
//! while its target does, so the resource manages its content:
//!
//! - **Identifier**: `project/<id>`, `folder/<id>` or `organization`.
//! - **Create** and **update**: `PUT` the whole document. Create
//!   replaces any bindings the target already had.
//! - **Delete**: `PUT` an empty document, removing every binding. A
//!   target that is gone counts as deleted. Destroy is prevented by
//!   default, because removing bindings can lock people (and the
//!   credentials Carina runs with) out.
//! - **Uncertain create**: `PUT` is idempotent, so the create is reported
//!   as not done and the next apply sends the same document again.

use crate::SakuraProvider;
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::openapi_runtime::ApiError;
use crate::schema::{IAM_ORGANIZATION_ID_POLICY, IAM_POLICY};
use crate::transport::Transport;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde::Serialize;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// Values of `target`.
pub(crate) const TARGETS: [&str; 3] = ["project", "folder", "organization"];
/// Values of a principal's `type`, as written in configurations.
pub(crate) const PRINCIPAL_TYPES: [&str; 3] = ["user", "group", "service_principal"];

/// Which policy resource a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Policy,
    OrganizationIdPolicy,
}

impl Kind {
    pub(crate) fn of(resource_type: &str) -> Option<Self> {
        match resource_type {
            IAM_POLICY => Some(Self::Policy),
            IAM_ORGANIZATION_ID_POLICY => Some(Self::OrganizationIdPolicy),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::Policy => IAM_POLICY,
            Self::OrganizationIdPolicy => IAM_ORGANIZATION_ID_POLICY,
        }
    }
}

/// The document a resource manages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Project(i64),
    Folder(i64),
    Organization,
    OrganizationId,
}

impl Target {
    fn kind(self) -> Kind {
        match self {
            Self::OrganizationId => Kind::OrganizationIdPolicy,
            _ => Kind::Policy,
        }
    }

    fn identifier(self) -> String {
        match self {
            Self::Project(id) => format!("project/{id}"),
            Self::Folder(id) => format!("folder/{id}"),
            Self::Organization | Self::OrganizationId => "organization".into(),
        }
    }

    fn parse(kind: Kind, identifier: &str) -> Result<Self, ProviderError> {
        if kind == Kind::OrganizationIdPolicy {
            return match identifier {
                "organization" => Ok(Self::OrganizationId),
                other => Err(invalid(format!(
                    "the organization ID policy's identifier is \"organization\", got {other:?}"
                ))),
            };
        }
        match identifier.split_once('/') {
            None if identifier == "organization" => Ok(Self::Organization),
            Some(("project", id)) => Ok(Self::Project(parse_id(id)?)),
            Some(("folder", id)) => Ok(Self::Folder(parse_id(id)?)),
            _ => Err(invalid(format!(
                "{identifier:?} is not project/<id>, folder/<id> or organization"
            ))),
        }
    }

    fn from_attrs(kind: Kind, attrs: &Attrs) -> Result<Self, ProviderError> {
        if kind == Kind::OrganizationIdPolicy {
            return Ok(Self::OrganizationId);
        }
        let target = attrs.required_string("target")?;
        let target_id = attrs.string("target_id")?.filter(|id| !id.is_empty());
        match (target.as_str(), target_id) {
            ("organization", None) => Ok(Self::Organization),
            ("organization", Some(_)) => Err(invalid(
                "target_id must be omitted for the organization policy",
            )),
            ("project", Some(id)) => Ok(Self::Project(parse_id(&id)?)),
            ("folder", Some(id)) => Ok(Self::Folder(parse_id(&id)?)),
            ("project" | "folder", None) => Err(invalid(format!(
                "target_id is required for a {target} policy"
            ))),
            (other, _) => Err(invalid(format!(
                "target must be one of {}, got {other:?}",
                TARGETS.join(", ")
            ))),
        }
    }

    fn attributes(self, bindings: Value) -> BTreeMap<String, Value> {
        let mut map = BTreeMap::from([("bindings".to_string(), bindings)]);
        let (target, target_id) = match self {
            Self::Project(id) => ("project", Some(id)),
            Self::Folder(id) => ("folder", Some(id)),
            Self::Organization => ("organization", None),
            Self::OrganizationId => return map,
        };
        map.insert("target".into(), Value::String(target.into()));
        if let Some(id) = target_id {
            map.insert("target_id".into(), Value::String(id.to_string()));
        }
        map
    }
}

fn parse_id(value: &str) -> Result<i64, ProviderError> {
    value
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| invalid(format!("target_id must be a numeric ID, got {value:?}")))
}

fn error(kind: Kind, error: &ApiError) -> ProviderError {
    provider_error(kind.resource_type(), error)
}

/// The API's principal type for a configured one.
fn api_principal_type(value: &str) -> Result<&'static str, ProviderError> {
    match value {
        "user" => Ok("user"),
        "group" => Ok("group"),
        "service_principal" => Ok("service-principal"),
        other => Err(invalid(format!(
            "principal type must be one of {}, got {other:?}",
            PRINCIPAL_TYPES.join(", ")
        ))),
    }
}

/// The `bindings` of a request body, from the configured bindings.
fn bindings_json(attrs: &Attrs) -> Result<Json, ProviderError> {
    let mut bindings = Vec::new();
    for binding in attrs.object_list("bindings")?.unwrap_or_default() {
        let role = binding.required_string("role")?;
        let mut principals = Vec::new();
        for principal in binding.object_list("principals")?.unwrap_or_default() {
            let kind = api_principal_type(&principal.required_string("type")?)?;
            let id = principal.required_string("id")?;
            let id = id
                .parse::<i64>()
                .map_err(|_| invalid(format!("principal id must be numeric, got {id:?}")))?;
            principals.push(json!({ "type": kind, "id": id }));
        }
        if principals.is_empty() {
            return Err(invalid(format!(
                "the binding of role {role:?} has no principals"
            )));
        }
        bindings.push(json!({
            "role": { "type": "preset", "id": role },
            "principals": principals,
        }));
    }
    Ok(Json::Array(bindings))
}

/// The `bindings` attribute, from a response's `bindings`.
fn bindings_value(bindings: &Json) -> Value {
    let principal = |principal: &Json| {
        let kind = match principal["type"].as_str().unwrap_or_default() {
            "service-principal" => "service_principal",
            other => other,
        };
        let id = match &principal["id"] {
            Json::Number(id) => id.to_string(),
            Json::String(id) => id.clone(),
            _ => String::new(),
        };
        Value::Map(BTreeMap::from([
            ("type".into(), Value::String(kind.into())),
            ("id".into(), Value::String(id)),
        ]))
    };
    let binding = |binding: &Json| {
        let principals = binding["principals"]
            .as_array()
            .map(|list| list.iter().map(principal).collect())
            .unwrap_or_default();
        Value::Map(BTreeMap::from([
            (
                "role".into(),
                Value::String(binding["role"]["id"].as_str().unwrap_or_default().into()),
            ),
            ("principals".into(), Value::List(principals)),
        ]))
    };
    Value::List(
        bindings
            .as_array()
            .map(|list| list.iter().map(binding).collect())
            .unwrap_or_default(),
    )
}

fn bindings_of<R: Serialize>(response: R) -> Json {
    serde_json::to_value(response)
        .map(|mut value| value["bindings"].take())
        .unwrap_or(Json::Null)
}

/// The policy's `bindings`, or `None` when the target is gone.
fn get<T: Transport>(
    provider: &SakuraProvider<T>,
    target: Target,
) -> Result<Option<Json>, ProviderError> {
    let client = provider.iam();
    let result = match target {
        Target::Project(id) => client.read_project_iam_policy(&id).map(bindings_of),
        Target::Folder(id) => client.read_folder_iam_policy(&id).map(bindings_of),
        Target::Organization => client.read_organization_iam_policy().map(bindings_of),
        Target::OrganizationId => client.read_organization_id_policy().map(bindings_of),
    };
    match result {
        Ok(bindings) => Ok(Some(bindings)),
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(error(target.kind(), &e)),
    }
}

/// Replace the policy's bindings with `bindings`, checked against the
/// spec's body first. The inner result is the API's: the stored bindings.
fn put<T: Transport>(
    provider: &SakuraProvider<T>,
    target: Target,
    bindings: Json,
) -> Result<Result<Json, ApiError>, ProviderError> {
    let client = provider.iam();
    let body = json!({ "bindings": bindings });
    let resource_type = target.kind().resource_type();
    Ok(match target {
        Target::Project(id) => client
            .update_project_iam_policy(&id, &request(resource_type, body)?)
            .map(bindings_of),
        Target::Folder(id) => client
            .update_folder_iam_policy(&id, &request(resource_type, body)?)
            .map(bindings_of),
        Target::Organization => client
            .update_organization_iam_policy(&request(resource_type, body)?)
            .map(bindings_of),
        Target::OrganizationId => client
            .update_organization_id_policy(&request(resource_type, body)?)
            .map(bindings_of),
    })
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    let target = Target::parse(kind, identifier.as_str())?;
    Ok(match get(provider, target)? {
        Some(bindings) => ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: target.attributes(bindings_value(&bindings)),
            },
        },
        None => ReadOutcome::NotFound { id: id.clone() },
    })
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let built = (|| {
        let attrs = Attrs::desired(&request_.resource.attributes)?;
        let target = Target::from_attrs(kind, &attrs)?;
        let bindings = bindings_json(&attrs)?;
        let identifier = AppliedIdentifier::new(target.identifier())
            .map_err(|_| invalid("empty policy identifier"))?;
        Ok((target, bindings, identifier))
    })();
    let (target, bindings, identifier) = match built {
        Ok(built) => built,
        Err(error) => return Err(attempt.not_created(error)),
    };
    match put(provider, target, bindings) {
        Err(error) => Err(attempt.not_created(error)),
        Ok(Ok(stored)) => Ok(attempt
            .issued(identifier, Sent::AllRequestAttributes)
            .succeeded(target.attributes(bindings_value(&stored)))),
        // Nothing to clean up: the next apply sends the same document.
        Ok(Err(e)) => Err(attempt.not_created(error(kind, &e))),
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request_: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    crate::attrs::check_patch_keys(kind.resource_type(), &request_, &["bindings"])?;
    let target = Target::parse(kind, identifier.as_str())?;
    let state = request_.state_after_patch();
    let bindings = bindings_json(&Attrs::persisted(&state.attributes)?)?;
    let stored = put(provider, target, bindings)?.map_err(|e| error(kind, &e))?;
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: persisted(target.attributes(bindings_value(&stored))),
            },
        },
    ))
}

pub(crate) fn delete<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    identifier: &AppliedIdentifier,
) -> Result<DeleteOutcome<Never>, ProviderError> {
    let target = Target::parse(kind, identifier.as_str())?;
    match put(provider, target, Json::Array(Vec::new()))? {
        Ok(_) => Ok(DeleteOutcome::Deleted),
        Err(e) if e.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(e) => Err(error(kind, &e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_round_trip() {
        for target in [
            Target::Project(113700000001),
            Target::Folder(113700000002),
            Target::Organization,
        ] {
            assert_eq!(
                Target::parse(Kind::Policy, &target.identifier()).unwrap(),
                target
            );
        }
        assert_eq!(
            Target::parse(Kind::OrganizationIdPolicy, "organization").unwrap(),
            Target::OrganizationId
        );
        for bad in ["project", "project/x", "org", "folder/0"] {
            assert!(Target::parse(Kind::Policy, bad).is_err(), "{bad}");
        }
        assert!(Target::parse(Kind::OrganizationIdPolicy, "project/1").is_err());
    }

    #[test]
    fn bindings_round_trip_through_the_api_shape() {
        let api = json!([{
            "role": { "type": "preset", "id": "viewer" },
            "principals": [
                { "type": "service-principal", "id": 2 },
                { "type": "user", "id": 1 },
            ],
        }]);
        let value = bindings_value(&api);
        let attrs = Attrs::desired(&BTreeMap::from([("bindings".to_string(), value)])).unwrap();
        assert_eq!(bindings_json(&attrs).unwrap(), api);
    }

    #[test]
    fn a_binding_needs_principals() {
        let attrs = Attrs::desired(&BTreeMap::from([(
            "bindings".to_string(),
            Value::List(vec![Value::Map(BTreeMap::from([
                ("role".into(), Value::String("viewer".into())),
                ("principals".into(), Value::List(Vec::new())),
            ]))]),
        )]))
        .unwrap();
        assert!(bindings_json(&attrs).is_err());
    }
}
