//! `sakura.simple_notification.Destination`, `.Group` and `.Routing`
//! lifecycles against sakumock.

mod support;

use carina_plugin_sdk::CarinaProvider;
use carina_plugin_sdk::types::*;
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const DESTINATION: &str = "simple_notification.Destination";
const GROUP: &str = "simple_notification.Group";
const ROUTING: &str = "simple_notification.Routing";

fn simple_notification() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("simplenotification")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_simple_notification_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn string(value: &str) -> Value {
    Value::String(value.into())
}

fn strings(values: &[&str]) -> Value {
    Value::StringList(values.iter().map(|value| value.to_string()).collect())
}

fn label(name: &str, value: &str) -> Value {
    Value::Map(BTreeMap::from([
        ("name".into(), string(name)),
        ("value".into(), string(value)),
    ]))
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
fn destination_group_routing_lifecycle() {
    let Some((_mock, provider)) = simple_notification() else {
        return;
    };

    // Destination.
    let destination_id = resource_id(DESTINATION, "ops_mail");
    let (destination, attributes) = create(
        &provider,
        &destination_id,
        BTreeMap::from([
            ("name".into(), string("ops mail")),
            ("description".into(), string("On-call mailbox")),
            ("tags".into(), strings(&["ops"])),
            ("type".into(), string("email")),
            ("value".into(), string("ops@example.com")),
        ]),
    );
    assert_eq!(attributes["destination_id"], string(destination.as_str()));
    assert_eq!(attributes["type"], string("email"));
    assert_eq!(attributes["value"], string("ops@example.com"));
    assert_eq!(attributes["tags"], strings(&["ops"]));
    assert!(attributes.contains_key("created_at"));
    assert_eq!(
        read(&provider, &destination_id, &destination),
        Some(attributes.clone())
    );

    // Switch it to a webhook and clear the description.
    let updated = update(
        &provider,
        &destination_id,
        &destination,
        &attributes,
        vec![
            PatchOp::Replace {
                key: "type".into(),
                value: string("webhook"),
            },
            PatchOp::Replace {
                key: "value".into(),
                value: string("https://example.com/hook"),
            },
            PatchOp::Remove {
                key: "description".into(),
            },
        ],
    )
    .unwrap();
    let observed = read(&provider, &destination_id, &destination).unwrap();
    assert_eq!(observed["type"], string("webhook"));
    assert_eq!(observed["value"], string("https://example.com/hook"));
    assert!(!observed.contains_key("description"));
    assert_eq!(updated.len(), observed.len());

    // Group.
    let group_id = resource_id(GROUP, "ops");
    let (group, attributes) = create(
        &provider,
        &group_id,
        BTreeMap::from([
            ("name".into(), string("ops")),
            ("destinations".into(), strings(&[destination.as_str()])),
        ]),
    );
    assert_eq!(attributes["group_id"], string(group.as_str()));
    assert_eq!(attributes["destinations"], strings(&[destination.as_str()]));
    assert_eq!(read(&provider, &group_id, &group), Some(attributes.clone()));
    update(
        &provider,
        &group_id,
        &group,
        &attributes,
        vec![PatchOp::Add {
            key: "tags".into(),
            value: strings(&["team"]),
        }],
    )
    .unwrap();
    assert_eq!(
        read(&provider, &group_id, &group).unwrap()["tags"],
        strings(&["team"])
    );

    // Routing. sakumock's only notification source has ID 1.
    let routing_id = resource_id(ROUTING, "prod_alerts");
    let (routing, attributes) = create(
        &provider,
        &routing_id,
        BTreeMap::from([
            ("name".into(), string("prod alerts")),
            ("source_id".into(), string("1")),
            ("target_group_id".into(), string(group.as_str())),
            (
                "match_labels".into(),
                Value::List(vec![label("environment", "production")]),
            ),
        ]),
    );
    assert_eq!(attributes["routing_id"], string(routing.as_str()));
    assert_eq!(
        attributes["match_labels"],
        Value::List(vec![label("environment", "production")])
    );
    assert_eq!(attributes["priority_rank"], Value::Int(1));
    assert_eq!(
        read(&provider, &routing_id, &routing),
        Some(attributes.clone())
    );
    update(
        &provider,
        &routing_id,
        &routing,
        &attributes,
        vec![PatchOp::Remove {
            key: "match_labels".into(),
        }],
    )
    .unwrap();
    let observed = read(&provider, &routing_id, &routing).unwrap();
    assert!(!observed.contains_key("match_labels"));
    assert_eq!(observed["priority_rank"], Value::Int(1));

    // A routing ID is not a destination.
    let error = provider
        .read(&destination_id, &routing, ReadRequest)
        .unwrap_err();
    assert!(
        format!("{error:?}").starts_with("InvalidInput("),
        "{error:?}"
    );

    delete_twice(&provider, &routing_id, &routing);
    delete_twice(&provider, &group_id, &group);
    delete_twice(&provider, &destination_id, &destination);
}

#[test]
fn invalid_settings_are_rejected_before_any_request() {
    let Some((_mock, provider)) = simple_notification() else {
        return;
    };
    let id = resource_id(GROUP, "bad");
    let step = carina_plugin_sdk::dispatch_create(
        &provider,
        &id,
        CreateRequest {
            resource: Resource {
                id: id.clone(),
                attributes: BTreeMap::from([
                    ("name".into(), string("bad")),
                    ("destinations".into(), strings(&["not-an-id"])),
                ]),
                directives: Default::default(),
            },
        },
    )
    .unwrap_err();
    assert!(
        format!("{step:?}").starts_with("NotCreated(InvalidInput("),
        "{step:?}"
    );
}
