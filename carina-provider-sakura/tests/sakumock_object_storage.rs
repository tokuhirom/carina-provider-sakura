//! `sakura.object_storage.*` lifecycles against sakumock.

mod support;

use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CarinaProvider, dispatch_create};
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const BUCKET: &str = "object_storage.Bucket";
const ENCRYPTION: &str = "object_storage.BucketEncryptionConfig";
const REPLICATION: &str = "object_storage.BucketReplicationConfig";
const PERMISSION: &str = "object_storage.Permission";

fn object_storage() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("objectstorage")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_object_storage_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn string(value: &str) -> Value {
    Value::String(value.into())
}

fn attributes(entries: &[(&str, Value)]) -> BTreeMap<String, Value> {
    entries
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect()
}

fn delete_twice(
    provider: &SakuraProvider<SignedTransport>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) {
    for _ in 0..2 {
        provider
            .delete(id, identifier, DeleteRequest::default())
            .unwrap();
    }
    assert_eq!(read(provider, id, identifier), None);
}

fn bucket(
    provider: &SakuraProvider<SignedTransport>,
    site: &str,
    name: &str,
) -> (ResourceId, AppliedIdentifier, BTreeMap<String, Value>) {
    let id = resource_id(BUCKET, name);
    let (identifier, attributes) = create(
        provider,
        &id,
        attributes(&[("site_id", string(site)), ("name", string(name))]),
    );
    (id, identifier, attributes)
}

#[test]
fn bucket_lifecycle() {
    let Some((_mock, provider)) = object_storage() else {
        return;
    };
    // The site account does not exist yet; creating the bucket makes it.
    let (id, identifier, created) = bucket(&provider, "isk01", "carina-logs");
    assert_eq!(identifier.as_str(), "isk01/carina-logs");
    assert_eq!(created["name"], string("carina-logs"));
    assert_eq!(created["site_id"], string("isk01"));
    assert_eq!(created["plan"], string("standard"));
    assert!(created.contains_key("resource_id"));
    assert_eq!(read(&provider, &id, &identifier), Some(created));
    delete_twice(&provider, &id, &identifier);
}

#[test]
fn bucket_names_are_checked() {
    let Some((_mock, provider)) = object_storage() else {
        return;
    };
    let id = resource_id(BUCKET, "bad");
    let verdict = dispatch_create(
        &provider,
        &id,
        CreateRequest {
            resource: Resource {
                id: id.clone(),
                attributes: attributes(&[
                    ("site_id", string("isk01")),
                    ("name", string("Not_A_Bucket")),
                ]),
                directives: Default::default(),
            },
        },
    )
    .unwrap_err();
    assert!(
        format!("{verdict:?}").starts_with("NotCreated(InvalidInput("),
        "{verdict:?}"
    );
}

#[test]
fn encryption_and_replication_lifecycle() {
    let Some((_mock, provider)) = object_storage() else {
        return;
    };
    let (source_id, source, _) = bucket(&provider, "isk01", "carina-data");
    let (dest_id, dest, _) = bucket(&provider, "tky01", "carina-data-replica");

    let id = resource_id(ENCRYPTION, "data");
    let (identifier, created) = create(
        &provider,
        &id,
        attributes(&[
            ("site_id", string("isk01")),
            ("bucket_name", string("carina-data")),
            ("kms_key_id", string("110000000001")),
        ]),
    );
    assert_eq!(identifier.as_str(), "isk01/carina-data");
    assert_eq!(created["kms_key_id"], string("110000000001"));
    assert!(created.contains_key("configured_at"));
    update(
        &provider,
        &id,
        &identifier,
        &created,
        vec![PatchOp::Replace {
            key: "kms_key_id".into(),
            value: string("110000000002"),
        }],
    )
    .unwrap();
    assert_eq!(
        read(&provider, &id, &identifier).unwrap()["kms_key_id"],
        string("110000000002")
    );
    delete_twice(&provider, &id, &identifier);

    let id = resource_id(REPLICATION, "data");
    let (identifier, created) = create(
        &provider,
        &id,
        attributes(&[
            ("site_id", string("isk01")),
            ("bucket_name", string("carina-data")),
            ("dest_bucket", string("carina-data-replica")),
        ]),
    );
    assert_eq!(created["dest_site_id"], string("tky01"));
    assert!(created.contains_key("config_status"));
    assert_eq!(read(&provider, &id, &identifier), Some(created));
    delete_twice(&provider, &id, &identifier);

    delete_twice(&provider, &dest_id, &dest);
    delete_twice(&provider, &source_id, &source);
}

#[test]
fn permission_lifecycle() {
    let Some((_mock, provider)) = object_storage() else {
        return;
    };
    let (bucket_id, bucket_identifier, _) = bucket(&provider, "isk01", "carina-assets");
    let control = |read: bool, write: bool| {
        Value::Map(attributes(&[
            ("bucket_name", string("carina-assets")),
            ("can_read", Value::Bool(read)),
            ("can_write", Value::Bool(write)),
        ]))
    };
    let id = resource_id(PERMISSION, "ci");
    let (identifier, created) = create(
        &provider,
        &id,
        attributes(&[
            ("site_id", string("isk01")),
            ("display_name", string("ci")),
            ("bucket_controls", Value::List(vec![control(true, false)])),
        ]),
    );
    let permission_id = match &created["permission_id"] {
        Value::String(id) => id.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(identifier.as_str(), format!("isk01/{permission_id}"));
    assert_eq!(
        created["bucket_controls"],
        Value::List(vec![control(true, false)])
    );
    assert_eq!(read(&provider, &id, &identifier), Some(created.clone()));

    update(
        &provider,
        &id,
        &identifier,
        &created,
        vec![
            PatchOp::Replace {
                key: "display_name".into(),
                value: string("ci deploy"),
            },
            PatchOp::Replace {
                key: "bucket_controls".into(),
                value: Value::List(vec![control(true, true)]),
            },
        ],
    )
    .unwrap();
    let observed = read(&provider, &id, &identifier).unwrap();
    assert_eq!(observed["display_name"], string("ci deploy"));
    assert_eq!(
        observed["bucket_controls"],
        Value::List(vec![control(true, true)])
    );

    delete_twice(&provider, &id, &identifier);
    delete_twice(&provider, &bucket_id, &bucket_identifier);
}
