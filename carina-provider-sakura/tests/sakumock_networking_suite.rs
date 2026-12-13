//! `sakura.networking_suite.*` lifecycles against sakumock.

mod support;

use carina_plugin_sdk::CarinaProvider;
use carina_plugin_sdk::types::*;
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const SUBNET_GROUP: &str = "networking_suite.SubnetGroup";
const SUBNET: &str = "networking_suite.Subnet";
const ADDRESS: &str = "networking_suite.Address";

fn networking_suite() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("networking-suite")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_networking_suite_endpoint(mock.endpoint());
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
fn subnet_group_subnet_and_address_lifecycle() {
    let Some((_mock, provider)) = networking_suite() else {
        return;
    };

    let group_id = resource_id(SUBNET_GROUP, "main");
    let desired = attributes(&[
        ("name", string("main")),
        ("description", string("main range")),
        ("ipv4_address_range_cidr", string("10.0.0.0/16")),
        ("region", string("is1")),
    ]);
    let (group, created) = create(&provider, &group_id, desired.clone());
    assert_has(&created, &desired);
    let group_srn = match &created["srn"] {
        Value::String(srn) => srn.clone(),
        other => panic!("srn: {other:?}"),
    };
    assert!(group_srn.ends_with(&format!(":{}", group.as_str())));
    assert_eq!(read(&provider, &group_id, &group), Some(created.clone()));
    let updated = update(
        &provider,
        &group_id,
        &group,
        &created,
        vec![PatchOp::Replace {
            key: "name".into(),
            value: string("primary"),
        }],
    )
    .unwrap();
    assert_eq!(updated["name"], PersistedValue::from(string("primary")));
    // The range cannot change in place.
    assert!(
        update(
            &provider,
            &group_id,
            &group,
            &created,
            vec![PatchOp::Replace {
                key: "ipv4_address_range_cidr".into(),
                value: string("10.1.0.0/16"),
            }],
        )
        .is_err()
    );

    let subnet_id = resource_id(SUBNET, "app");
    let desired = attributes(&[
        ("name", string("app")),
        ("subnet_group_srn", string(&group_srn)),
        ("ipv4_address_range_cidr", string("10.0.1.0/24")),
        ("zone", string("is1c")),
    ]);
    let (subnet, created) = create(&provider, &subnet_id, desired.clone());
    assert_has(&created, &desired);
    assert_eq!(read(&provider, &subnet_id, &subnet), Some(created.clone()));
    let updated = update(
        &provider,
        &subnet_id,
        &subnet,
        &created,
        vec![PatchOp::Add {
            key: "description".into(),
            value: string("app servers"),
        }],
    )
    .unwrap();
    assert_eq!(
        updated["description"],
        PersistedValue::from(string("app servers"))
    );
    let subnet_srn = created["srn"].clone();

    // Schema defaults filled in, as Carina sends them; the address is
    // picked by the API.
    let address_id = resource_id(ADDRESS, "seg");
    let desired = attributes(&[
        ("subnet_srn", subnet_srn.clone()),
        ("address_type", string("SERVICE_ENDPOINT_GATEWAY_ADDRESS")),
        ("ip_version", string("IPv4")),
    ]);
    let (address, created) = create(&provider, &address_id, desired.clone());
    assert_has(&created, &desired);
    assert!(created.contains_key("ip_address"));
    assert_eq!(
        read(&provider, &address_id, &address),
        Some(created.clone())
    );
    // A chosen address.
    let fixed_id = resource_id(ADDRESS, "fixed");
    let desired = attributes(&[
        ("subnet_srn", subnet_srn),
        ("ip_address", string("10.0.1.200")),
    ]);
    let (fixed, created) = create(&provider, &fixed_id, desired.clone());
    assert_has(&created, &desired);

    delete_twice(&provider, &fixed_id, &fixed);
    delete_twice(&provider, &address_id, &address);
    delete_twice(&provider, &subnet_id, &subnet);
    delete_twice(&provider, &group_id, &group);
}
