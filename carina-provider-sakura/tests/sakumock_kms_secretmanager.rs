//! `sakura.kms.Key` and `sakura.secret_manager.Vault` lifecycles against
//! sakumock.

mod support;

use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CarinaProvider, dispatch_create};
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const KEY: &str = "kms.Key";
const VAULT: &str = "secret_manager.Vault";

fn kms() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("kms")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_kms_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn secretmanager() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("secretmanager")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_secretmanager_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn string(value: &str) -> Value {
    Value::String(value.into())
}

fn tags(values: &[&str]) -> Value {
    Value::StringList(values.iter().map(|value| value.to_string()).collect())
}

// -- sakura.kms.Key -----------------------------------------------------------

#[test]
fn key_create_read_update_delete() {
    let Some((_mock, provider)) = kms() else {
        return;
    };
    let id = resource_id(KEY, "app");
    let (identifier, attributes) = create(
        &provider,
        &id,
        BTreeMap::from([
            ("name".into(), string("app-key")),
            ("description".into(), string("Application data")),
            ("tags".into(), tags(&["app"])),
        ]),
    );
    assert_eq!(attributes["key_id"], string(identifier.as_str()));
    assert_eq!(attributes["status"], string("active"));
    assert_eq!(attributes["tags"], tags(&["app"]));
    assert!(attributes.contains_key("latest_version"));
    assert!(attributes.contains_key("created_at"));
    assert_eq!(read(&provider, &id, &identifier), Some(attributes.clone()));

    // Rename, clear the description and suspend the key.
    let updated = update(
        &provider,
        &id,
        &identifier,
        &attributes,
        vec![
            PatchOp::Replace {
                key: "name".into(),
                value: string("app-key-2"),
            },
            PatchOp::Remove {
                key: "description".into(),
            },
            PatchOp::Replace {
                key: "status".into(),
                value: string("suspended"),
            },
        ],
    )
    .unwrap();
    assert_eq!(updated["name"], string("app-key-2").into());
    assert_eq!(updated["status"], string("suspended").into());
    assert!(!updated.contains_key("description"), "{updated:?}");
    assert_eq!(updated["tags"], tags(&["app"]).into());

    // Delete schedules destruction; the key then reads as gone.
    provider
        .delete(&id, &identifier, DeleteRequest::default())
        .unwrap();
    assert_eq!(read(&provider, &id, &identifier), None);
    provider
        .delete(&id, &identifier, DeleteRequest::default())
        .unwrap();
}

#[test]
fn key_created_with_a_status_takes_a_second_request() {
    let Some((_mock, provider)) = kms() else {
        return;
    };
    let id = resource_id(KEY, "restricted");
    let (identifier, attributes) = create(
        &provider,
        &id,
        BTreeMap::from([
            ("name".into(), string("restricted-key")),
            ("status".into(), string("restricted")),
        ]),
    );
    assert_eq!(attributes["status"], string("restricted"));
    assert_eq!(read(&provider, &id, &identifier), Some(attributes));
}

#[test]
fn key_rejects_unknown_statuses_and_long_names() {
    let Some((_mock, provider)) = kms() else {
        return;
    };
    for attributes in [
        BTreeMap::from([
            ("name".into(), string("k")),
            ("status".into(), string("destroyed")),
        ]),
        BTreeMap::from([("name".into(), Value::String("k".repeat(256)))]),
    ] {
        let id = resource_id(KEY, "bad");
        let verdict = dispatch_create(
            &provider,
            &id,
            CreateRequest {
                resource: Resource {
                    id: id.clone(),
                    attributes,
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
}

// -- sakura.secret_manager.Vault -----------------------------------------------

#[test]
fn vault_create_read_update_delete() {
    let Some((_mock, provider)) = secretmanager() else {
        return;
    };
    let id = resource_id(VAULT, "app");
    let (identifier, attributes) = create(
        &provider,
        &id,
        BTreeMap::from([
            ("name".into(), string("app-secrets")),
            ("kms_key_id".into(), string("110000000001")),
            ("tags".into(), tags(&["app", "prod"])),
        ]),
    );
    assert_eq!(attributes["vault_id"], string(identifier.as_str()));
    assert_eq!(attributes["kms_key_id"], string("110000000001"));
    assert_eq!(attributes["tags"], tags(&["app", "prod"]));
    assert!(!attributes.contains_key("description"));
    assert!(attributes.contains_key("created_at"));
    assert_eq!(read(&provider, &id, &identifier), Some(attributes.clone()));

    let updated = update(
        &provider,
        &id,
        &identifier,
        &attributes,
        vec![
            PatchOp::Replace {
                key: "description".into(),
                value: string("Secrets of the app"),
            },
            PatchOp::Remove { key: "tags".into() },
        ],
    )
    .unwrap();
    assert_eq!(updated["description"], string("Secrets of the app").into());
    assert!(!updated.contains_key("tags"), "{updated:?}");
    assert_eq!(updated["kms_key_id"], string("110000000001").into());

    // The KMS key cannot change in place.
    let current = read(&provider, &id, &identifier).unwrap();
    let error = update(
        &provider,
        &id,
        &identifier,
        &current,
        vec![PatchOp::Replace {
            key: "kms_key_id".into(),
            value: string("110000000002"),
        }],
    )
    .unwrap_err();
    assert!(
        format!("{error:?}").starts_with("InvalidInput("),
        "{error:?}"
    );

    provider
        .delete(&id, &identifier, DeleteRequest::default())
        .unwrap();
    assert_eq!(read(&provider, &id, &identifier), None);
    provider
        .delete(&id, &identifier, DeleteRequest::default())
        .unwrap();
}
