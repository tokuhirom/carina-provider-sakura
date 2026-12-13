//! `sakura.addon.*` lifecycles against sakumock.

mod support;

use carina_plugin_sdk::protocol::types::{CreateProgress, CreateStep as WireCreateStep};
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{
    CarinaProvider, PollFinality, PollRequest, dispatch_create, dispatch_poll_create,
};
use carina_provider_sakura::{CreateToken, SakuraProvider};
use std::collections::BTreeMap;
use std::time::Duration;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

fn addon(flags: &[&str]) -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service_with("addon", flags)?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_addon_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn attributes(entries: &[(&str, Value)]) -> BTreeMap<String, Value> {
    entries
        .iter()
        .map(|(key, value)| (key.to_string(), value.clone()))
        .collect()
}

fn location() -> (&'static str, Value) {
    ("location", Value::String("japaneast".into()))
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

#[test]
fn every_family_creates_reads_and_deletes() {
    let Some((_mock, provider)) = addon(&[]) else {
        return;
    };
    let families: Vec<(&str, BTreeMap<String, Value>)> = vec![
        (
            "addon.Ai",
            attributes(&[location(), ("sku", Value::Int(1))]),
        ),
        (
            "addon.Datalake",
            attributes(&[
                location(),
                ("performance", Value::Int(1)),
                ("redundancy", Value::Int(3)),
            ]),
        ),
        ("addon.Dwh", attributes(&[location()])),
        ("addon.Etl", attributes(&[location()])),
        ("addon.Query", attributes(&[location()])),
        (
            "addon.Search",
            attributes(&[
                location(),
                ("sku", Value::Int(2)),
                ("replica_count", Value::Int(2)),
                ("partition_count", Value::Int(1)),
            ]),
        ),
        (
            "addon.Streaming",
            attributes(&[location(), ("unit_count", Value::String("10".into()))]),
        ),
    ];
    for (resource_type, desired) in families {
        let id = resource_id(resource_type, "main");
        let (identifier, created) = create(&provider, &id, desired.clone());
        for (key, value) in &desired {
            assert_eq!(created.get(key), Some(value), "{resource_type}.{key}");
        }
        let (group, deployment) = identifier.as_str().split_once('/').unwrap();
        assert_eq!(
            created["resource_group_name"],
            Value::String(group.into()),
            "{resource_type}"
        );
        assert_eq!(created["deployment_name"], Value::String(deployment.into()));
        assert!(created.contains_key("url"), "{resource_type}");
        assert_eq!(read(&provider, &id, &identifier), Some(created.clone()));
        let replaced = update(
            &provider,
            &id,
            &identifier,
            &created,
            vec![PatchOp::Replace {
                key: "location".into(),
                value: Value::String("japanwest".into()),
            }],
        );
        assert!(replaced.is_err(), "{resource_type} has no update");
        delete_twice(&provider, &id, &identifier);
    }
}

#[test]
fn create_waits_for_the_deployment() {
    let Some((_mock, provider)) = addon(&["--provisioning-delay", "2s"]) else {
        return;
    };
    let id = resource_id("addon.Dwh", "main");
    let request = CreateRequest {
        resource: Resource {
            id: id.clone(),
            attributes: attributes(&[location()]),
            directives: Default::default(),
        },
    };
    let step = dispatch_create(&provider, &id, request.clone()).unwrap();
    let WireCreateStep::Pending(pending) = step else {
        panic!("expected a pending create, got {step:?}");
    };
    assert_eq!(pending.token, CreateToken::Deploying);
    let identifier = pending.identifier().cloned().expect("an issued identifier");
    // Not readable while the deployment runs.
    assert_eq!(read(&provider, &id, &identifier), None);

    let poll = |progress: CreateProgress| {
        dispatch_poll_create(
            &provider,
            &id,
            request.clone(),
            progress,
            pending.sent.clone(),
            CreateToken::Deploying,
            PollRequest {
                finality: PollFinality::Continue,
            },
        )
        .unwrap()
    };
    let step = poll(pending.progress.clone());
    assert!(matches!(step, WireCreateStep::Pending(_)), "{step:?}");

    std::thread::sleep(Duration::from_millis(2300));
    let step = poll(pending.progress.clone());
    let WireCreateStep::Success {
        identifier: done,
        attributes,
    } = step
    else {
        panic!("expected the create to finish, got {step:?}");
    };
    assert_eq!(done, identifier);
    assert_eq!(attributes["location"], Value::String("japaneast".into()));
    delete_twice(&provider, &id, &identifier);
}

#[test]
fn front_door_families_create_reads_and_delete() {
    let Some((_mock, provider)) = addon(&[]) else {
        return;
    };
    for resource_type in ["addon.Cdn", "addon.Ddos", "addon.Waf"] {
        let id = resource_id(resource_type, "main");
        let desired = attributes(&[
            location(),
            ("pricing_level", Value::Int(2)),
            ("patterns", Value::List(vec![Value::String("/*".into())])),
            (
                "origin",
                Value::Map(BTreeMap::from([
                    (
                        "host_name".into(),
                        Value::String("origin.example.com".into()),
                    ),
                    (
                        "host_header".into(),
                        Value::String("www.example.com".into()),
                    ),
                ])),
            ),
        ]);
        let (identifier, created) = create(&provider, &id, desired.clone());
        for (key, value) in &desired {
            assert_eq!(created.get(key), Some(value), "{resource_type}.{key}");
        }
        assert_eq!(read(&provider, &id, &identifier), Some(created));
        delete_twice(&provider, &id, &identifier);
    }
}
