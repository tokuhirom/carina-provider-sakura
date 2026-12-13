//! `sakura.iam.GroupMembership`: the users in an IAM group.
//!
//! Lifecycle:
//!
//! - **Identifier**: the group ID. There is one membership list per group.
//! - **Create** and **update**: `PUT /groups/{id}/memberships` with the
//!   whole list, which replaces it. A `PUT` repeated after an uncertain
//!   outcome does no harm, so a create is never uncertain.
//! - **Delete**: `PUT` an empty list. A group that is already gone counts
//!   as deleted.
//! - An empty group has no membership: reading it reports the membership
//!   as gone, and the list must name at least one user.

use crate::SakuraProvider;
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::openapi_runtime::ApiError;
use crate::schema::IAM_GROUP_MEMBERSHIP;
use crate::transport::Transport;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::json;
use std::collections::BTreeMap;

pub(crate) const USERS: &str = "compat_user_ids";

fn error(e: &ApiError) -> ProviderError {
    provider_error(IAM_GROUP_MEMBERSHIP, e)
}

fn group_id(value: &str) -> Result<i64, ProviderError> {
    value
        .parse()
        .map_err(|_| invalid(format!("{value:?} is not a group ID")))
}

fn attributes(group: i64, users: &[i64]) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("group_id".to_string(), Value::String(group.to_string())),
        (
            USERS.to_string(),
            Value::List(users.iter().map(|u| Value::String(u.to_string())).collect()),
        ),
    ])
}

fn observe<T: Transport>(
    provider: &SakuraProvider<T>,
    group: i64,
) -> Result<Option<BTreeMap<String, Value>>, ProviderError> {
    match provider.iam().list_memberships(&group) {
        Ok(m) => {
            let users: Vec<i64> = m.compat_users.iter().map(|u| u.id).collect();
            Ok((!users.is_empty()).then(|| attributes(group, &users)))
        }
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(error(&e)),
    }
}

/// Replace the group's members.
fn put<T: Transport>(
    provider: &SakuraProvider<T>,
    group: i64,
    users: &[i64],
) -> Result<(), ProviderError> {
    let users: Vec<_> = users.iter().map(|id| json!({ "id": id })).collect();
    let body = request(IAM_GROUP_MEMBERSHIP, json!({ "compat_users": users }))?;
    provider
        .iam()
        .update_memberships(&group, &body)
        .map(|_| ())
        .map_err(|e| error(&e))
}

fn desired_users(attrs: &Attrs) -> Result<Vec<i64>, ProviderError> {
    let users: Vec<i64> = attrs
        .string_list(USERS)?
        .unwrap_or_default()
        .iter()
        .map(|id| {
            id.parse()
                .map_err(|_| invalid(format!("{USERS}: {id:?} is not a user ID")))
        })
        .collect::<Result<_, _>>()?;
    if users.is_empty() {
        return Err(invalid(format!(
            "{USERS} must name at least one user; remove the membership to empty the group"
        )));
    }
    Ok(users)
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    Ok(match observe(provider, group_id(identifier.as_str())?)? {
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
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let built = (|| {
        let attrs = Attrs::desired(&request_.resource.attributes)?;
        let group = group_id(&attrs.required_string("group_id")?)?;
        let identifier =
            AppliedIdentifier::new(group.to_string()).map_err(|_| invalid("empty group ID"))?;
        Ok::<_, ProviderError>((group, desired_users(&attrs)?, identifier))
    })();
    let (group, users, identifier) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    if let Err(e) = put(provider, group, &users) {
        return Err(attempt.not_created(e));
    }
    match observe(provider, group) {
        Ok(Some(attributes)) => Ok(attempt
            .issued(identifier, Sent::AllRequestAttributes)
            .succeeded(attributes)),
        Ok(None) => Err(attempt.not_created(invalid(format!("group {group} no longer exists")))),
        Err(e) => Err(attempt.not_created(e)),
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request_: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    crate::attrs::check_patch_keys(IAM_GROUP_MEMBERSHIP, &request_, &[USERS])?;
    let state = request_.state_after_patch();
    let attrs = Attrs::persisted(&state.attributes)?;
    let group = group_id(identifier.as_str())?;
    put(provider, group, &desired_users(&attrs)?)?;
    let attributes = observe(provider, group)?
        .ok_or_else(|| invalid(format!("group {group} no longer exists")))?;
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
    let group = group_id(identifier.as_str())?;
    let body = request(IAM_GROUP_MEMBERSHIP, json!({ "compat_users": [] }))?;
    match provider.iam().update_memberships(&group, &body) {
        Ok(_) => Ok(DeleteOutcome::Deleted),
        Err(e) if e.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(e) => Err(error(&e)),
    }
}
