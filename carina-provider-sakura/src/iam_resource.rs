//! IAM resources: `sakura.iam.Project`, `.Folder`, `.Group`,
//! `.ServicePrincipal` and `.ServicePrincipalKey`.
//!
//! Lifecycle:
//!
//! - **Identifier**: the server-assigned ID. IAM IDs are integers; the
//!   provider writes them as strings, like every other SAKURA Cloud ID it
//!   reports. A service principal key, which the API addresses through
//!   its service principal, is `<service_principal_id>/<key_id>`.
//! - **Create**: `POST`. A key is uploaded (`upload-key`) from a public key
//!   the user holds, and disabled afterwards when `enabled = false`.
//! - **Update**: `PUT` for names and descriptions. A project's
//!   `parent_folder_id` and a folder's `parent_id` change in place with
//!   `move-projects` / `move-folders`. A key changes only `enabled`
//!   (`enable` / `disable`).
//! - **Delete**: `DELETE`; an already deleted item counts as deleted.
//! - **Uncertain create**: a project is adopted by its unique code; the
//!   others when exactly one item matches the request. A key is never
//!   adopted (its ID is the only way to tell keys apart); the error names
//!   the service principal to check.
//! - Not managed: group memberships (compat users), API keys, users.

use crate::SakuraProvider;
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::iam::types::{Folder, Group, Project, ServicePrincipal, ServicePrincipalKey};
use crate::openapi_runtime::ApiError;
use crate::schema::{
    IAM_FOLDER, IAM_GROUP, IAM_PROJECT, IAM_SERVICE_PRINCIPAL, IAM_SERVICE_PRINCIPAL_KEY,
};
use crate::transport::Transport;
use carina_plugin_sdk::protocol::types::Observation;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::json;
use std::collections::BTreeMap;

/// Page size and the most pages walked while recovering a create.
const PER_PAGE: i64 = 100;
const MAX_PAGES: i64 = 20;

/// Which IAM resource a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Project,
    Folder,
    Group,
    ServicePrincipal,
    ServicePrincipalKey,
}

impl Kind {
    pub(crate) fn of(resource_type: &str) -> Option<Self> {
        match resource_type {
            IAM_PROJECT => Some(Self::Project),
            IAM_FOLDER => Some(Self::Folder),
            IAM_GROUP => Some(Self::Group),
            IAM_SERVICE_PRINCIPAL => Some(Self::ServicePrincipal),
            IAM_SERVICE_PRINCIPAL_KEY => Some(Self::ServicePrincipalKey),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::Project => IAM_PROJECT,
            Self::Folder => IAM_FOLDER,
            Self::Group => IAM_GROUP,
            Self::ServicePrincipal => IAM_SERVICE_PRINCIPAL,
            Self::ServicePrincipalKey => IAM_SERVICE_PRINCIPAL_KEY,
        }
    }

    /// Attributes that change in place.
    fn updatable(self) -> &'static [&'static str] {
        match self {
            Self::Project => &["name", "description", "parent_folder_id"],
            Self::Folder => &["name", "description", "parent_id"],
            Self::Group | Self::ServicePrincipal => &["name", "description"],
            Self::ServicePrincipalKey => &["enabled"],
        }
    }
}

fn error(kind: Kind, error: &ApiError) -> ProviderError {
    provider_error(kind.resource_type(), error)
}

/// An IAM ID written as a string attribute.
fn id_attr(attrs: &Attrs, key: &str) -> Result<Option<i64>, ProviderError> {
    attrs
        .string(key)?
        .filter(|value| !value.is_empty())
        .map(|value| parse_id(key, &value))
        .transpose()
}

fn parse_id(key: &str, value: &str) -> Result<i64, ProviderError> {
    value
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| invalid(format!("{key} must be a numeric ID, got {value:?}")))
}

fn description(attrs: &Attrs) -> Result<String, ProviderError> {
    Ok(attrs.string("description")?.unwrap_or_default())
}

fn identifier(id: impl ToString) -> Result<AppliedIdentifier, ProviderError> {
    AppliedIdentifier::new(id.to_string()).map_err(|_| invalid("the API returned an empty ID"))
}

/// `<service_principal_id>/<key_id>`.
fn key_identifier(identifier: &AppliedIdentifier) -> Result<(i64, uuid::Uuid), ProviderError> {
    let (sp, key) = identifier.as_str().split_once('/').ok_or_else(|| {
        invalid(format!(
            "{:?} is not <service_principal_id>/<key_id>",
            identifier.as_str()
        ))
    })?;
    let key = key
        .parse()
        .map_err(|_| invalid(format!("{key:?} is not a service principal key ID")))?;
    Ok((parse_id("service_principal_id", sp)?, key))
}

fn common(
    map: &mut BTreeMap<String, Value>,
    id_attribute: &str,
    id: i64,
    name: &str,
    description: &str,
    created_at: Option<&str>,
) {
    map.insert(id_attribute.into(), Value::String(id.to_string()));
    map.insert("name".into(), Value::String(name.into()));
    if !description.is_empty() {
        map.insert("description".into(), Value::String(description.into()));
    }
    if let Some(created_at) = created_at.filter(|c| !c.is_empty()) {
        map.insert("created_at".into(), Value::String(created_at.into()));
    }
}

fn project_attributes(project: &Project) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    common(
        &mut map,
        "project_id",
        project.id,
        &project.name,
        &project.description,
        Some(&project.created_at),
    );
    map.insert("code".into(), Value::String(project.code.to_string()));
    map.insert("status".into(), Value::String(project.status.to_string()));
    if let Some(parent) = project.parent_folder_id {
        map.insert("parent_folder_id".into(), Value::String(parent.to_string()));
    }
    map
}

fn folder_attributes(folder: &Folder) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    common(
        &mut map,
        "folder_id",
        folder.id,
        &folder.name,
        &folder.description,
        Some(&folder.created_at),
    );
    if let Some(parent) = folder.parent_id {
        map.insert("parent_id".into(), Value::String(parent.to_string()));
    }
    map
}

fn group_attributes(group: &Group) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    common(
        &mut map,
        "group_id",
        group.id,
        &group.name,
        &group.description,
        Some(&group.created_at),
    );
    map
}

fn service_principal_attributes(sp: &ServicePrincipal) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    common(
        &mut map,
        "service_principal_id",
        sp.id,
        &sp.name,
        &sp.description,
        sp.created_at.as_deref(),
    );
    map.insert(
        "project_id".into(),
        Value::String(sp.project_id.to_string()),
    );
    map
}

fn key_attributes(service_principal_id: i64, key: &ServicePrincipalKey) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::from([
        (
            "service_principal_id".into(),
            Value::String(service_principal_id.to_string()),
        ),
        ("key_id".into(), Value::String(key.id.to_string())),
        ("kid".into(), Value::String(key.kid.clone())),
        (
            "public_key".into(),
            Value::String(key.public_key.to_string()),
        ),
        (
            "enabled".into(),
            Value::Bool(key.status.to_string() == "enabled"),
        ),
        ("created_at".into(), Value::String(key.created_at.clone())),
    ]);
    if let Some(expires) = key.key_expires_at.clone().filter(|e| !e.is_empty()) {
        map.insert("key_expires_at".into(), Value::String(expires));
    }
    map
}

fn find_key<T: Transport>(
    provider: &SakuraProvider<T>,
    service_principal_id: i64,
    key_id: uuid::Uuid,
) -> Result<Option<ServicePrincipalKey>, ApiError> {
    let client = provider.iam();
    for page in 1..=MAX_PAGES {
        let list = match client.list_service_principal_keys(
            &service_principal_id,
            Some(&page),
            Some(&PER_PAGE),
            None,
        ) {
            Ok(list) => list,
            Err(error) if error.is_not_found() => return Ok(None),
            Err(error) => return Err(error),
        };
        let done = list.next.is_none();
        if let Some(key) = list.items.into_iter().find(|key| key.id == key_id) {
            return Ok(Some(key));
        }
        if done {
            break;
        }
    }
    Ok(None)
}

/// Observed attributes, or `None` when the item is gone.
fn observe<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    identifier: &AppliedIdentifier,
) -> Result<Option<BTreeMap<String, Value>>, ProviderError> {
    let client = provider.iam();
    let not_found = |result: Result<BTreeMap<String, Value>, ApiError>| match result {
        Ok(map) => Ok(Some(map)),
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(error(kind, &e)),
    };
    match kind {
        Kind::ServicePrincipalKey => {
            let (sp, key) = key_identifier(identifier)?;
            Ok(find_key(provider, sp, key)
                .map_err(|e| error(kind, &e))?
                .map(|key| key_attributes(sp, &key)))
        }
        _ => {
            let id = parse_id("identifier", identifier.as_str())?;
            not_found(match kind {
                Kind::Project => client.read_project(&id).map(|p| project_attributes(&p)),
                Kind::Folder => client.read_folder(&id).map(|f| folder_attributes(&f)),
                Kind::Group => client.read_group(&id).map(|g| group_attributes(&g)),
                _ => client
                    .read_service_principal(&id)
                    .map(|sp| service_principal_attributes(&sp)),
            })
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

/// The one item an uncertain create may have made, by `matches`.
fn adopt<I>(
    mut list_page: impl FnMut(i64) -> Result<(Vec<I>, bool), ApiError>,
    matches: impl Fn(&I) -> bool,
) -> Option<I> {
    let mut found = Vec::new();
    for page in 1..=MAX_PAGES {
        let (items, more) = list_page(page).ok()?;
        found.extend(items.into_iter().filter(|item| matches(item)));
        if !more {
            break;
        }
    }
    (found.len() == 1).then(|| found.pop()).flatten()
}

/// A created item: its identifier and observed attributes.
type Created = (AppliedIdentifier, BTreeMap<String, Value>);

fn create_item<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    attrs: &Attrs,
) -> Result<Result<Created, (ApiError, String)>, ProviderError> {
    let client = provider.iam();
    let name = attrs.required_string("name")?;
    let description = description(attrs)?;
    let lost = |error: ApiError, what: String| Ok(Err((error, what)));
    match kind {
        Kind::Project => {
            let code = attrs.required_string("code")?;
            let parent = id_attr(attrs, "parent_folder_id")?;
            let mut body = json!({ "code": code, "name": name, "description": description });
            // The project create body rejects a null parent; omit it instead.
            if let Some(parent) = parent {
                body["parent_folder_id"] = json!(parent);
            }
            let body = request(kind.resource_type(), body)?;
            match client.create_project(&body) {
                Ok(p) => Ok(Ok((identifier(p.id)?, project_attributes(&p)))),
                Err(e) if e.outcome_unknown() => {
                    let found = adopt(
                        |page| {
                            client
                                .list_projects(Some(&page), Some(&PER_PAGE), None, None, None)
                                .map(|l| (l.items, l.next.is_some()))
                        },
                        |p| p.code.to_string() == code,
                    );
                    match found {
                        Some(p) => Ok(Ok((identifier(p.id)?, project_attributes(&p)))),
                        None => lost(e, format!("a project with code {code:?}")),
                    }
                }
                Err(e) => Err(error(kind, &e)),
            }
        }
        Kind::Folder => {
            let parent = id_attr(attrs, "parent_id")?;
            let body = request(
                kind.resource_type(),
                json!({ "name": name, "description": description, "parent_id": parent }),
            )?;
            match client.create_folder(&body) {
                Ok(f) => Ok(Ok((identifier(f.id)?, folder_attributes(&f)))),
                Err(e) if e.outcome_unknown() => {
                    let found = adopt(
                        |page| {
                            client
                                .list_folders(Some(&page), Some(&PER_PAGE), Some(&name), None)
                                .map(|l| (l.items, l.next.is_some()))
                        },
                        |f| f.name == name && f.parent_id == parent && f.description == description,
                    );
                    match found {
                        Some(f) => Ok(Ok((identifier(f.id)?, folder_attributes(&f)))),
                        None => lost(e, format!("a folder named {name:?}")),
                    }
                }
                Err(e) => Err(error(kind, &e)),
            }
        }
        Kind::Group => {
            let body = request(
                kind.resource_type(),
                json!({ "name": name, "description": description }),
            )?;
            match client.create_group(&body) {
                Ok(g) => Ok(Ok((identifier(g.id)?, group_attributes(&g)))),
                Err(e) if e.outcome_unknown() => {
                    let found = adopt(
                        |page| {
                            client
                                .list_groups(Some(&page), Some(&PER_PAGE), None, None)
                                .map(|l| (l.items, l.next.is_some()))
                        },
                        |g| g.name == name && g.description == description,
                    );
                    match found {
                        Some(g) => Ok(Ok((identifier(g.id)?, group_attributes(&g)))),
                        None => lost(e, format!("a group named {name:?}")),
                    }
                }
                Err(e) => Err(error(kind, &e)),
            }
        }
        Kind::ServicePrincipal => {
            let project_id =
                id_attr(attrs, "project_id")?.ok_or_else(|| invalid("project_id is required"))?;
            let body = request(
                kind.resource_type(),
                json!({ "project_id": project_id, "name": name, "description": description }),
            )?;
            match client.create_service_principal(&body) {
                Ok(sp) => Ok(Ok((identifier(sp.id)?, service_principal_attributes(&sp)))),
                Err(e) if e.outcome_unknown() => {
                    let found = adopt(
                        |page| {
                            client
                                .list_service_principals(
                                    Some(&page),
                                    Some(&PER_PAGE),
                                    Some(&project_id),
                                    None,
                                )
                                .map(|l| (l.items, l.next.is_some()))
                        },
                        |sp| {
                            sp.name == name
                                && sp.project_id == project_id
                                && sp.description == description
                        },
                    );
                    match found {
                        Some(sp) => Ok(Ok((identifier(sp.id)?, service_principal_attributes(&sp)))),
                        None => lost(e, format!("a service principal named {name:?}")),
                    }
                }
                Err(e) => Err(error(kind, &e)),
            }
        }
        Kind::ServicePrincipalKey => unreachable!("keys are created by create_key"),
    }
}

fn create_key<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::ServicePrincipalKey;
    let built = (|| {
        let sp = id_attr(attrs, "service_principal_id")?
            .ok_or_else(|| invalid("service_principal_id is required"))?;
        let public_key = attrs.required_string("public_key")?;
        if !public_key.contains("PUBLIC KEY") {
            return Err(invalid(
                "public_key must be a PEM-encoded RSA public key (BEGIN PUBLIC KEY)",
            ));
        }
        let body: crate::iam::types::UploadServicePrincipalKeyBody =
            request(kind.resource_type(), json!({ "public_key": public_key }))?;
        Ok((sp, body, attrs.bool_or("enabled", true)?))
    })();
    let (sp, body, enabled) = match built {
        Ok(built) => built,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let client = provider.iam();
    let key = match client.upload_service_principal_key(&sp, &body) {
        Ok(key) => key,
        Err(e) if e.outcome_unknown() => {
            return Err(attempt.not_created(
                ProviderError::api_error(format!(
                    "the upload may have reached SAKURA Cloud ({e}); check the keys of \
                     service principal {sp} and import or delete a new one before retrying"
                ))
                .for_provider(crate::PROVIDER_NAME)
                .with_operation(format!(
                    "{}.uploadServicePrincipalKey",
                    kind.resource_type()
                )),
            ));
        }
        Err(e) => return Err(attempt.not_created(error(kind, &e))),
    };
    let identifier = match identifier(format!("{sp}/{}", key.id)) {
        Ok(identifier) => identifier,
        Err(error) => return Err(attempt.not_created(error)),
    };
    if enabled {
        return Ok(attempt
            .issued(identifier, Sent::AllRequestAttributes)
            .succeeded(key_attributes(sp, &key)));
    }
    // The key exists (enabled) from here on.
    let issued = attempt.issued(
        identifier,
        Sent::only(["service_principal_id", "public_key"]),
    );
    match client.disable_service_principal_key(&sp, &key.id) {
        Ok(key) => Ok(issued.succeeded(key_attributes(sp, &key))),
        Err(e) => {
            let observation = match read(provider, kind, id, issued.identifier()) {
                Ok(outcome) => Observation::Read(outcome),
                Err(error) => Observation::ReadFailed(error),
            };
            Err(issued.identifier_reported(observation, error(kind, &e)))
        }
    }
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
        Err(error) => return Err(attempt.not_created(error)),
    };
    if kind == Kind::ServicePrincipalKey {
        return create_key(provider, id, &attrs, attempt);
    }
    match create_item(provider, kind, &attrs) {
        Ok(Ok((identifier, attributes))) => Ok(attempt
            .issued(identifier, Sent::AllRequestAttributes)
            .succeeded(attributes)),
        Ok(Err((e, what))) => Err(attempt.not_created(
            ProviderError::api_error(format!(
                "the create request may have reached SAKURA Cloud ({e}); check for {what} \
                 before retrying"
            ))
            .for_provider(crate::PROVIDER_NAME)
            .with_operation(format!("{}.create", kind.resource_type())),
        )),
        Err(error) => Err(attempt.not_created(error)),
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request_: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    let mut put = false;
    let mut moved = false;
    for op in &request_.patch.ops {
        match op.key() {
            "parent_folder_id" | "parent_id" => moved = true,
            "enabled" => {}
            key if kind.updatable().contains(&key) => put = true,
            key => {
                return Err(invalid(format!(
                    "{key} cannot be updated in place on {}",
                    kind.resource_type()
                )));
            }
        }
    }
    let state = request_.state_after_patch();
    let attrs = Attrs::persisted(&state.attributes)?;
    let client = provider.iam();
    let e = |e: ApiError| error(kind, &e);
    match kind {
        Kind::ServicePrincipalKey => {
            let (sp, key) = key_identifier(identifier)?;
            if attrs.bool_or("enabled", true)? {
                client.enable_service_principal_key(&sp, &key).map_err(e)?;
            } else {
                client.disable_service_principal_key(&sp, &key).map_err(e)?;
            }
        }
        _ => {
            let item = parse_id("identifier", identifier.as_str())?;
            let name = attrs.required_string("name")?;
            let description = description(&attrs)?;
            let body = json!({ "name": name, "description": description });
            if put {
                match kind {
                    Kind::Project => {
                        client
                            .update_project(&item, &request(kind.resource_type(), body)?)
                            .map_err(e)?;
                    }
                    Kind::Folder => {
                        client
                            .update_folder(&item, &request(kind.resource_type(), body)?)
                            .map_err(e)?;
                    }
                    Kind::Group => {
                        client
                            .update_group(&item, &request(kind.resource_type(), body)?)
                            .map_err(e)?;
                    }
                    _ => {
                        client
                            .update_service_principal(&item, &request(kind.resource_type(), body)?)
                            .map_err(e)?;
                    }
                }
            }
            if moved && kind == Kind::Project {
                let parent = id_attr(&attrs, "parent_folder_id")?;
                let body = request(
                    kind.resource_type(),
                    json!({ "project_ids": [item], "parent_folder_id": parent }),
                )?;
                client.move_projects(&body).map_err(e)?;
            }
            if moved && kind == Kind::Folder {
                let parent = id_attr(&attrs, "parent_id")?;
                let body = request(
                    kind.resource_type(),
                    json!({ "folder_ids": [item], "parent_id": parent }),
                )?;
                client.move_folders(&body).map_err(e)?;
            }
        }
    }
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
    let client = provider.iam();
    let result = match kind {
        Kind::ServicePrincipalKey => {
            let (sp, key) = key_identifier(identifier)?;
            client.delete_service_principal_key(&sp, &key)
        }
        _ => {
            let item = parse_id("identifier", identifier.as_str())?;
            match kind {
                Kind::Project => client.delete_project(&item),
                Kind::Folder => client.delete_folder(&item),
                Kind::Group => client.delete_group(&item),
                _ => client.delete_service_principal(&item),
            }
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
    fn key_identifiers_round_trip() {
        let identifier =
            AppliedIdentifier::new("113700000001/3fa85f64-5717-4562-b3fc-2c963f66afa6").unwrap();
        let (sp, key) = key_identifier(&identifier).unwrap();
        assert_eq!(sp, 113700000001);
        assert_eq!(key.to_string(), "3fa85f64-5717-4562-b3fc-2c963f66afa6");
        for bad in [
            "113700000001",
            "x/3fa85f64-5717-4562-b3fc-2c963f66afa6",
            "1/not-a-uuid",
        ] {
            assert!(
                key_identifier(&AppliedIdentifier::new(bad).unwrap()).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn ids_are_numeric() {
        assert_eq!(
            parse_id("project_id", "113700000001").unwrap(),
            113700000001
        );
        assert!(parse_id("project_id", "abc").is_err());
        assert!(parse_id("project_id", "0").is_err());
    }
}
