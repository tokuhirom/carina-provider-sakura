//! Object Storage resources: `sakura.object_storage.Bucket`,
//! `.BucketEncryptionConfig`, `.BucketReplicationConfig` and
//! `.Permission`.
//!
//! Lifecycle:
//!
//! - **Identifier**: `<site_id>/<bucket name>` for a bucket and its
//!   configurations, `<site_id>/<permission id>` for a permission.
//! - **Bucket**: created through the federation API after making sure the
//!   site account exists (as the Terraform provider does); read from the
//!   site's bucket list (there is no single-bucket read); deleted through
//!   the federation API. Nothing changes in place.
//! - **Encryption**: `PUT` on create and update, `DELETE` on delete.
//! - **Replication**: `POST` on create, `DELETE` on delete; nothing
//!   changes in place.
//! - **Permission**: `POST`, `PUT` (whole document), `DELETE`. Its access
//!   keys are not managed: their secrets would land in the state.
//! - **Uncertain create**: a bucket is adopted when the site lists it (the
//!   list is the account's own buckets); a permission when exactly one has
//!   the requested name. `PUT`-style configurations are retried by the
//!   next apply.

use crate::SakuraProvider;
use crate::attrs::{Attrs, invalid, persisted, request};
use crate::errors::provider_error;
use crate::objectstorage::types::{BucketName, Permission, PermissionsDataItem};
use crate::objectstorage::{fed_endpoint, site_endpoint, valid_site_id};
use crate::openapi_runtime::ApiError;
use crate::schema::{
    OBJECT_STORAGE_BUCKET, OBJECT_STORAGE_BUCKET_ENCRYPTION_CONFIG,
    OBJECT_STORAGE_BUCKET_REPLICATION_CONFIG, OBJECT_STORAGE_PERMISSION,
};
use crate::transport::Transport;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::json;
use std::collections::BTreeMap;

/// Which Object Storage resource a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Bucket,
    Encryption,
    Replication,
    Permission,
}

impl Kind {
    pub(crate) fn of(resource_type: &str) -> Option<Self> {
        match resource_type {
            OBJECT_STORAGE_BUCKET => Some(Self::Bucket),
            OBJECT_STORAGE_BUCKET_ENCRYPTION_CONFIG => Some(Self::Encryption),
            OBJECT_STORAGE_BUCKET_REPLICATION_CONFIG => Some(Self::Replication),
            OBJECT_STORAGE_PERMISSION => Some(Self::Permission),
            _ => None,
        }
    }

    fn resource_type(self) -> &'static str {
        match self {
            Self::Bucket => OBJECT_STORAGE_BUCKET,
            Self::Encryption => OBJECT_STORAGE_BUCKET_ENCRYPTION_CONFIG,
            Self::Replication => OBJECT_STORAGE_BUCKET_REPLICATION_CONFIG,
            Self::Permission => OBJECT_STORAGE_PERMISSION,
        }
    }

    /// Attributes that change in place.
    fn updatable(self) -> &'static [&'static str] {
        match self {
            Self::Bucket | Self::Replication => &[],
            Self::Encryption => &["kms_key_id"],
            Self::Permission => &["display_name", "bucket_controls"],
        }
    }
}

fn error(kind: Kind, error: &ApiError) -> ProviderError {
    provider_error(kind.resource_type(), error)
}

fn site_id(value: &str) -> Result<String, ProviderError> {
    if valid_site_id(value) {
        Ok(value.to_string())
    } else {
        Err(invalid(format!(
            "site_id must be a site ID such as isk01, got {value:?}"
        )))
    }
}

fn bucket_name(value: &str) -> Result<BucketName, ProviderError> {
    BucketName::try_from(value).map_err(|_| {
        invalid(format!(
            "{value:?} is not a bucket name: 3 to 64 lowercase letters, digits and hyphens, \
             starting and ending with a letter or digit"
        ))
    })
}

/// `<site_id>/<rest>` split and checked.
fn split_identifier(identifier: &AppliedIdentifier) -> Result<(String, String), ProviderError> {
    let (site, rest) = identifier.as_str().split_once('/').ok_or_else(|| {
        invalid(format!(
            "{:?} is not <site_id>/<name or id>",
            identifier.as_str()
        ))
    })?;
    Ok((site_id(site)?, rest.to_string()))
}

fn identifier(
    site: &str,
    rest: impl std::fmt::Display,
) -> Result<AppliedIdentifier, ProviderError> {
    AppliedIdentifier::new(format!("{site}/{rest}")).map_err(|_| invalid("empty identifier"))
}

fn permission_id(value: &str) -> Result<i64, ProviderError> {
    value
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| invalid(format!("{value:?} is not a permission ID")))
}

fn string(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

// -- Bucket --------------------------------------------------------------------

fn bucket_attributes(
    site: &str,
    bucket: &crate::objectstorage::types::BucketListResponseBody,
) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::from([
        ("site_id".into(), string(site)),
        ("name".into(), string(bucket.name.to_string())),
        ("resource_id".into(), string(bucket.resource_id.to_string())),
    ]);
    if let Some(plan) = bucket.plan.as_ref().and_then(|plan| plan.type_.as_ref()) {
        map.insert("plan".into(), string(plan.to_string()));
    }
    map
}

/// The bucket's attributes from the site list, or `None` when not listed.
fn find_bucket<T: Transport>(
    provider: &SakuraProvider<T>,
    site: &str,
    name: &str,
) -> Result<Option<BTreeMap<String, Value>>, ApiError> {
    let endpoint = site_endpoint(provider.object_storage_root(), site);
    let client = provider.object_storage(&endpoint);
    let list = match client.list_buckets() {
        Ok(list) => list,
        // No site account yet: no buckets either.
        Err(e) if e.is_not_found() => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(list
        .data
        .iter()
        .find(|bucket| bucket.name.as_str() == name)
        .map(|bucket| bucket_attributes(site, bucket)))
}

/// Create the site account unless it exists.
fn ensure_account<T: Transport>(provider: &SakuraProvider<T>, site: &str) -> Result<(), ApiError> {
    let endpoint = site_endpoint(provider.object_storage_root(), site);
    let client = provider.object_storage(&endpoint);
    match client.read_account() {
        Ok(_) => Ok(()),
        Err(e) if e.is_not_found() => match client.create_account() {
            Ok(_) => Ok(()),
            // Created concurrently.
            Err(e) if e.status().is_some_and(|s| s.as_u16() == 409) => Ok(()),
            Err(e) => Err(e),
        },
        Err(e) => Err(e),
    }
}

fn create_bucket<T: Transport>(
    provider: &SakuraProvider<T>,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::Bucket;
    let built = (|| {
        let site = site_id(&attrs.required_string("site_id")?)?;
        let name = bucket_name(&attrs.required_string("name")?)?;
        let body = request(kind.resource_type(), json!({ "cluster_id": site }))?;
        let identifier = identifier(&site, &*name)?;
        Ok((site, name, body, identifier))
    })();
    let (site, name, body, identifier) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    if let Err(e) = ensure_account(provider, &site) {
        return Err(attempt.not_created(error(kind, &e)));
    }
    let fed = fed_endpoint(provider.object_storage_root());
    let result = provider.object_storage(&fed).create_bucket(&name, &body);
    let adopt = |cause: ProviderError| match find_bucket(provider, &site, &name) {
        Ok(Some(attributes)) => Ok(attributes),
        _ => Err(cause),
    };
    let attributes = match result {
        Ok(_) => adopt(invalid(format!(
            "bucket {} was created but site {site} does not list it",
            *name
        ))),
        Err(e) if e.outcome_unknown() => adopt(
            ProviderError::api_error(format!(
                "the create request may have reached SAKURA Cloud ({e}); check for bucket \
                 {} in site {site} before retrying",
                *name
            ))
            .for_provider(crate::PROVIDER_NAME),
        ),
        Err(e) => Err(error(kind, &e)),
    };
    match attributes {
        Ok(attributes) => Ok(attempt
            .issued(identifier, Sent::AllRequestAttributes)
            .succeeded(attributes)),
        Err(e) => Err(attempt.not_created(e)),
    }
}

// -- Encryption ----------------------------------------------------------------

fn encryption_attributes(
    site: &str,
    bucket: &str,
    kms_key_id: &str,
    configured_at: impl std::fmt::Display,
) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("site_id".into(), string(site)),
        ("bucket_name".into(), string(bucket)),
        ("kms_key_id".into(), string(kms_key_id)),
        ("configured_at".into(), string(configured_at.to_string())),
    ])
}

fn put_encryption<T: Transport>(
    provider: &SakuraProvider<T>,
    site: &str,
    bucket: &BucketName,
    kms_key_id: &str,
) -> Result<Result<BTreeMap<String, Value>, ApiError>, ProviderError> {
    let body = request(
        Kind::Encryption.resource_type(),
        json!({ "kms_key_id": kms_key_id }),
    )?;
    let endpoint = site_endpoint(provider.object_storage_root(), site);
    Ok(provider
        .object_storage(&endpoint)
        .update_bucket_encryption(bucket, &body)
        .map(|r| encryption_attributes(site, bucket, &r.data.kms_key_id, r.data.configured_at.0)))
}

// -- Replication ---------------------------------------------------------------

fn replication_attributes(
    replication: &crate::objectstorage::types::ModelReplication,
) -> BTreeMap<String, Value> {
    BTreeMap::from([
        (
            "site_id".into(),
            string(replication.source_bucket.cluster_id.clone()),
        ),
        (
            "bucket_name".into(),
            string(replication.source_bucket.name.to_string()),
        ),
        (
            "dest_bucket".into(),
            string(replication.dest_bucket.name.to_string()),
        ),
        (
            "dest_site_id".into(),
            string(replication.dest_bucket.cluster_id.clone()),
        ),
        (
            "config_status".into(),
            string(replication.config_status.to_string()),
        ),
        (
            "created_at".into(),
            string(replication.created_at.to_rfc3339()),
        ),
    ])
}

// -- Permission ----------------------------------------------------------------

fn bucket_controls_json(attrs: &Attrs) -> Result<serde_json::Value, ProviderError> {
    let mut controls = Vec::new();
    for control in attrs.object_list("bucket_controls")?.unwrap_or_default() {
        let bucket = bucket_name(&control.required_string("bucket_name")?)?;
        controls.push(json!({
            "bucket_name": &*bucket,
            "can_read": control.bool_or("can_read", false)?,
            "can_write": control.bool_or("can_write", false)?,
        }));
    }
    Ok(serde_json::Value::Array(controls))
}

fn permission_body(
    attrs: &Attrs,
) -> Result<crate::objectstorage::types::PermissionBucketControlsBody, ProviderError> {
    request(
        Kind::Permission.resource_type(),
        json!({
            "display_name": attrs.required_string("display_name")?,
            "bucket_controls": bucket_controls_json(attrs)?,
        }),
    )
}

fn permission_attributes(site: &str, item: &PermissionsDataItem) -> BTreeMap<String, Value> {
    let controls = item
        .bucket_controls
        .0
        .iter()
        .map(|control| {
            Value::Map(BTreeMap::from([
                (
                    "bucket_name".into(),
                    string(control.bucket_name.to_string()),
                ),
                ("can_read".into(), Value::Bool(*control.can_read)),
                ("can_write".into(), Value::Bool(*control.can_write)),
            ]))
        })
        .collect();
    BTreeMap::from([
        ("site_id".into(), string(site)),
        ("permission_id".into(), string(item.id.0.to_string())),
        ("display_name".into(), string(item.display_name.to_string())),
        ("bucket_controls".into(), Value::List(controls)),
        ("created_at".into(), string(item.created_at.0.to_rfc3339())),
    ])
}

/// A single permission as a list item, so both shapes share one mapping.
fn permission_item(permission: Permission) -> Result<PermissionsDataItem, ProviderError> {
    serde_json::to_value(permission.data)
        .and_then(serde_json::from_value)
        .map_err(|e| invalid(format!("unexpected permission response: {e}")))
}

fn create_permission<T: Transport>(
    provider: &SakuraProvider<T>,
    attrs: &Attrs,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let kind = Kind::Permission;
    let built = (|| {
        Ok((
            site_id(&attrs.required_string("site_id")?)?,
            permission_body(attrs)?,
        ))
    })();
    let (site, body) = match built {
        Ok(built) => built,
        Err(e) => return Err(attempt.not_created(e)),
    };
    let endpoint = site_endpoint(provider.object_storage_root(), &site);
    let client = provider.object_storage(&endpoint);
    let item = match client.create_permission(&body) {
        Ok(permission) => permission_item(permission),
        Err(e) if e.outcome_unknown() => {
            let found: Vec<PermissionsDataItem> = client
                .list_permissions()
                .map(|list| {
                    list.data
                        .into_iter()
                        .filter(|p| p.display_name.as_str() == body.display_name.as_str())
                        .collect()
                })
                .unwrap_or_default();
            match <[PermissionsDataItem; 1]>::try_from(found) {
                Ok([item]) => Ok(item),
                Err(_) => Err(ProviderError::api_error(format!(
                    "the create request may have reached SAKURA Cloud ({e}); check for a \
                     permission named {:?} in site {site} before retrying",
                    body.display_name.as_str()
                ))
                .for_provider(crate::PROVIDER_NAME)),
            }
        }
        Err(e) => Err(error(kind, &e)),
    };
    let created = item.and_then(|item| {
        Ok((
            identifier(&site, item.id.0)?,
            permission_attributes(&site, &item),
        ))
    });
    match created {
        Ok((identifier, attributes)) => Ok(attempt
            .issued(identifier, Sent::AllRequestAttributes)
            .succeeded(attributes)),
        Err(e) => Err(attempt.not_created(e)),
    }
}

// -- Dispatch ------------------------------------------------------------------

/// Observed attributes, or `None` when the resource is gone.
fn observe<T: Transport>(
    provider: &SakuraProvider<T>,
    kind: Kind,
    identifier: &AppliedIdentifier,
) -> Result<Option<BTreeMap<String, Value>>, ProviderError> {
    let (site, rest) = split_identifier(identifier)?;
    let root = provider.object_storage_root();
    let gone = |e: ApiError| {
        if e.is_not_found() {
            Ok(None)
        } else {
            Err(error(kind, &e))
        }
    };
    match kind {
        Kind::Bucket => {
            let name = bucket_name(&rest)?;
            find_bucket(provider, &site, &name).map_err(|e| error(kind, &e))
        }
        Kind::Encryption => {
            let bucket = bucket_name(&rest)?;
            let endpoint = site_endpoint(root, &site);
            match provider
                .object_storage(&endpoint)
                .read_bucket_encryption(&bucket)
            {
                Ok(r) => Ok(Some(encryption_attributes(
                    &site,
                    &bucket,
                    &r.data.kms_key_id,
                    r.data.configured_at.0,
                ))),
                Err(e) => gone(e),
            }
        }
        Kind::Replication => {
            let bucket = bucket_name(&rest)?;
            let endpoint = fed_endpoint(root);
            match provider
                .object_storage(&endpoint)
                .read_bucket_replication(&bucket)
            {
                Ok(r) => Ok(Some(replication_attributes(&r.data))),
                Err(e) => gone(e),
            }
        }
        Kind::Permission => {
            let id = permission_id(&rest)?;
            let endpoint = site_endpoint(root, &site);
            match provider.object_storage(&endpoint).read_permission(&id) {
                Ok(permission) => Ok(Some(permission_attributes(
                    &site,
                    &permission_item(permission)?,
                ))),
                Err(e) => gone(e),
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
    request_: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let attrs = match Attrs::desired(&request_.resource.attributes) {
        Ok(attrs) => attrs,
        Err(e) => return Err(attempt.not_created(e)),
    };
    match kind {
        Kind::Bucket => create_bucket(provider, &attrs, attempt),
        Kind::Permission => create_permission(provider, &attrs, attempt),
        Kind::Encryption | Kind::Replication => {
            let built = (|| {
                let site = site_id(&attrs.required_string("site_id")?)?;
                let bucket = bucket_name(&attrs.required_string("bucket_name")?)?;
                let identifier = identifier(&site, &*bucket)?;
                Ok((site, bucket, identifier))
            })();
            let (site, bucket, identifier) = match built {
                Ok(built) => built,
                Err(e) => return Err(attempt.not_created(e)),
            };
            let result = if kind == Kind::Encryption {
                attrs
                    .required_string("kms_key_id")
                    .and_then(|key| put_encryption(provider, &site, &bucket, &key))
            } else {
                attrs.required_string("dest_bucket").and_then(|dest| {
                    let body = request(kind.resource_type(), json!({ "dest_bucket": dest }))?;
                    let endpoint = fed_endpoint(provider.object_storage_root());
                    Ok(provider
                        .object_storage(&endpoint)
                        .create_bucket_replication(&bucket, &body)
                        .map(|r| replication_attributes(&r.data)))
                })
            };
            match result {
                Ok(Ok(attributes)) => Ok(attempt
                    .issued(identifier, Sent::AllRequestAttributes)
                    .succeeded(attributes)),
                Ok(Err(e)) => Err(attempt.not_created(error(kind, &e))),
                Err(e) => Err(attempt.not_created(e)),
            }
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
    crate::attrs::check_patch_keys(kind.resource_type(), &request_, kind.updatable())?;
    let (site, rest) = split_identifier(identifier)?;
    let state = request_.state_after_patch();
    let attrs = Attrs::persisted(&state.attributes)?;
    match kind {
        Kind::Encryption => {
            let bucket = bucket_name(&rest)?;
            put_encryption(
                provider,
                &site,
                &bucket,
                &attrs.required_string("kms_key_id")?,
            )?
            .map_err(|e| error(kind, &e))?;
        }
        Kind::Permission => {
            let id = permission_id(&rest)?;
            let endpoint = site_endpoint(provider.object_storage_root(), &site);
            provider
                .object_storage(&endpoint)
                .update_permission(&id, &permission_body(&attrs)?)
                .map_err(|e| error(kind, &e))?;
        }
        // check_patch_keys allows no keys for the others.
        Kind::Bucket | Kind::Replication => {}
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
    let (site, rest) = split_identifier(identifier)?;
    let root = provider.object_storage_root();
    let result = match kind {
        Kind::Bucket => {
            let endpoint = fed_endpoint(root);
            provider
                .object_storage(&endpoint)
                .delete_bucket(&bucket_name(&rest)?.to_string())
        }
        Kind::Encryption => {
            let endpoint = site_endpoint(root, &site);
            provider
                .object_storage(&endpoint)
                .delete_bucket_encryption(&bucket_name(&rest)?.to_string())
        }
        Kind::Replication => {
            let endpoint = fed_endpoint(root);
            provider
                .object_storage(&endpoint)
                .delete_bucket_replication(&bucket_name(&rest)?.to_string())
        }
        Kind::Permission => {
            let endpoint = site_endpoint(root, &site);
            provider
                .object_storage(&endpoint)
                .delete_permission(&permission_id(&rest)?)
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
    fn identifiers_are_checked() {
        let ok = AppliedIdentifier::new("isk01/my-bucket").unwrap();
        assert_eq!(
            split_identifier(&ok).unwrap(),
            ("isk01".to_string(), "my-bucket".to_string())
        );
        for bad in ["isk01", "ISK01/my-bucket", "../x/my-bucket"] {
            assert!(
                split_identifier(&AppliedIdentifier::new(bad).unwrap()).is_err(),
                "{bad}"
            );
        }
        assert!(bucket_name("My_Bucket").is_err());
        assert!(bucket_name("ab").is_err());
        assert!(bucket_name("my-bucket").is_ok());
    }
}
