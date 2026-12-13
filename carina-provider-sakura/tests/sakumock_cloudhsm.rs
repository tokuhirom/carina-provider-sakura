//! `sakura.cloudhsm.*` lifecycles against sakumock.

mod support;

use carina_plugin_sdk::CarinaProvider;
use carina_plugin_sdk::types::*;
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const CLOUDHSM: &str = "cloudhsm.CloudHSM";
const CLIENT: &str = "cloudhsm.Client";
const LICENSE: &str = "cloudhsm.License";
const PEER: &str = "cloudhsm.Peer";

const CERT: &str = include_str!("fixtures/apigw/rsa.crt");

fn cloudhsm() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("cloudhsm")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_cloudhsm_endpoint(format!("{}/is1b/api/cloud/1.1", mock.endpoint()));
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

fn assert_has(created: &BTreeMap<String, Value>, desired: &BTreeMap<String, Value>) {
    for (key, value) in desired {
        assert_eq!(created.get(key), Some(value), "{key}");
    }
}

#[test]
fn license_lifecycle() {
    let Some((_mock, provider)) = cloudhsm() else {
        return;
    };
    let license_id = resource_id(LICENSE, "main");
    let desired = attributes(&[
        ("name", string("main")),
        ("service_class", string("cloud/cloudhsm/license/l7")),
        ("tags", Value::List(vec![string("prod")])),
    ]);
    let (license, created) = create(&provider, &license_id, desired.clone());
    assert_has(&created, &desired);
    assert_eq!(created["license_id"], string(license.as_str()));
    assert_eq!(
        read(&provider, &license_id, &license),
        Some(created.clone())
    );
    let updated = update(
        &provider,
        &license_id,
        &license,
        &created,
        vec![PatchOp::Add {
            key: "description".into(),
            value: string("for the app"),
        }],
    )
    .unwrap();
    assert_eq!(
        updated["description"],
        PersistedValue::from(string("for the app"))
    );
    delete_twice(&provider, &license_id, &license);
}

#[test]
fn cloudhsm_client_and_peer_lifecycle() {
    let Some((_mock, provider)) = cloudhsm() else {
        return;
    };
    let hsm_id = resource_id(CLOUDHSM, "main");
    let desired = attributes(&[
        ("name", string("main")),
        ("ipv4_network_address", string("192.168.100.0")),
        ("ipv4_prefix_length", Value::Int(24)),
    ]);
    let (hsm, created) = create(&provider, &hsm_id, desired.clone());
    assert_has(&created, &desired);
    assert_eq!(created["cloudhsm_id"], string(hsm.as_str()));
    assert!(created.contains_key("ipv4_address"));
    assert_eq!(read(&provider, &hsm_id, &hsm), Some(created.clone()));
    let updated = update(
        &provider,
        &hsm_id,
        &hsm,
        &created,
        vec![PatchOp::Replace {
            key: "name".into(),
            value: string("primary"),
        }],
    )
    .unwrap();
    assert_eq!(updated["name"], PersistedValue::from(string("primary")));

    let client_id = resource_id(CLIENT, "app");
    let desired = attributes(&[
        ("cloudhsm_id", string(hsm.as_str())),
        ("name", string("app")),
        ("certificate", string(CERT)),
    ]);
    let (client, created) = create(&provider, &client_id, desired.clone());
    assert_eq!(created["name"], string("app"));
    assert!(created.contains_key("client_id"));
    assert_eq!(read(&provider, &client_id, &client), Some(created.clone()));
    let updated = update(
        &provider,
        &client_id,
        &client,
        &created,
        vec![PatchOp::Replace {
            key: "name".into(),
            value: string("app2"),
        }],
    )
    .unwrap();
    assert_eq!(updated["name"], PersistedValue::from(string("app2")));

    let peer_id = resource_id(PEER, "office");
    let desired = attributes(&[
        ("cloudhsm_id", string(hsm.as_str())),
        ("router_id", string("113700000999")),
        ("secret_key", string("PAIRINGSECRETKEY")),
    ]);
    let (peer, created) = create(&provider, &peer_id, desired);
    assert_eq!(created["router_id"], string("113700000999"));
    // Write-only: never read back.
    assert!(!created.contains_key("secret_key"));
    assert_eq!(read(&provider, &peer_id, &peer), Some(created.clone()));

    delete_twice(&provider, &peer_id, &peer);
    delete_twice(&provider, &client_id, &client);
    delete_twice(&provider, &hsm_id, &hsm);
}
