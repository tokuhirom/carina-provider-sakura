//! SimpleMQ queue API calls and the `sakura.simple_mq.Queue` lifecycle
//! against sakumock.

mod support;

use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CarinaProvider, dispatch_create};
use carina_provider_sakura::SakuraProvider;
use carina_provider_sakura::simple_mq_queue::list_simple_mq_queues;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const QUEUE: &str = "simple_mq.Queue";

fn start() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("simplemq")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_simple_mq_queue_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn tags(values: &[&str]) -> Value {
    Value::StringList(values.iter().map(|value| value.to_string()).collect())
}

#[test]
fn queue_with_defaults_needs_one_request() {
    let Some((_mock, provider)) = start() else {
        return;
    };
    let id = resource_id(QUEUE, "jobs");
    let (identifier, attributes) = create(
        &provider,
        &id,
        BTreeMap::from([("name".into(), Value::String("jobs-queue".into()))]),
    );
    assert_eq!(attributes["name"], Value::String("jobs-queue".into()));
    assert_eq!(
        attributes["queue_id"],
        Value::String(identifier.as_str().into())
    );
    assert_eq!(attributes["visibility_timeout_seconds"], Value::Int(30));
    assert_eq!(attributes["expire_seconds"], Value::Int(345_600));
    assert!(!attributes.contains_key("description"));
    assert!(!attributes.contains_key("tags"));
    assert!(attributes.contains_key("created_at"));
    assert_eq!(read(&provider, &id, &identifier), Some(attributes));
}

#[test]
fn queue_create_read_update_delete() {
    let Some((_mock, provider)) = start() else {
        return;
    };
    let id = resource_id(QUEUE, "orders");

    // Non-default settings take a POST and a PUT.
    let (identifier, attributes) = create(
        &provider,
        &id,
        BTreeMap::from([
            ("name".into(), Value::String("orders".into())),
            ("description".into(), Value::String("Order events".into())),
            ("tags".into(), tags(&["app", "orders"])),
            ("visibility_timeout_seconds".into(), Value::Int(60)),
            ("expire_seconds".into(), Value::Int(86_400)),
        ]),
    );
    assert_eq!(
        attributes["description"],
        Value::String("Order events".into())
    );
    assert_eq!(attributes["tags"], tags(&["app", "orders"]));
    assert_eq!(attributes["visibility_timeout_seconds"], Value::Int(60));
    assert_eq!(attributes["expire_seconds"], Value::Int(86_400));
    assert_eq!(read(&provider, &id, &identifier), Some(attributes.clone()));

    // Change the settings and tags in place.
    let updated = update(
        &provider,
        &id,
        &identifier,
        &attributes,
        vec![
            PatchOp::Replace {
                key: "visibility_timeout_seconds".into(),
                value: Value::Int(120),
            },
            PatchOp::Replace {
                key: "tags".into(),
                value: tags(&["app"]),
            },
        ],
    )
    .unwrap();
    assert_eq!(
        updated["visibility_timeout_seconds"],
        PersistedValue::Int(120)
    );
    assert_eq!(updated["expire_seconds"], PersistedValue::Int(86_400));
    assert_eq!(updated["tags"], tags(&["app"]).into());
    assert_eq!(
        updated["description"],
        Value::String("Order events".into()).into()
    );

    // Removing the description and the tags clears them.
    let current = read(&provider, &id, &identifier).unwrap();
    let cleared = update(
        &provider,
        &id,
        &identifier,
        &current,
        vec![
            PatchOp::Remove {
                key: "description".into(),
            },
            PatchOp::Remove { key: "tags".into() },
        ],
    )
    .unwrap();
    assert!(!cleared.contains_key("description"), "{cleared:?}");
    assert!(!cleared.contains_key("tags"), "{cleared:?}");

    // The name cannot change in place.
    let error = update(
        &provider,
        &id,
        &identifier,
        &current,
        vec![PatchOp::Replace {
            key: "name".into(),
            value: Value::String("renamed".into()),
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
    // Deleting again is a no-op.
    provider
        .delete(&id, &identifier, DeleteRequest::default())
        .unwrap();
}

#[test]
fn duplicate_queue_names_are_rejected_without_tracking() {
    let Some((_mock, provider)) = start() else {
        return;
    };
    let attributes = BTreeMap::from([("name".into(), Value::String("dup-queue".into()))]);
    create(&provider, &resource_id(QUEUE, "first"), attributes.clone());

    let id = resource_id(QUEUE, "second");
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
    // 409 proves nothing was created, so the verdict is NotCreated.
    assert!(
        format!("{verdict:?}").starts_with("NotCreated(InvalidInput("),
        "{verdict:?}"
    );
}

#[test]
fn invalid_names_are_rejected_before_any_request() {
    let Some((_mock, provider)) = start() else {
        return;
    };
    let id = resource_id(QUEUE, "bad");
    let verdict = dispatch_create(
        &provider,
        &id,
        CreateRequest {
            resource: Resource {
                id: id.clone(),
                attributes: BTreeMap::from([("name".into(), Value::String("bad_q".into()))]),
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
fn filtered_list_returns_simple_mq_queues() {
    let Some((mock, provider)) = start() else {
        return;
    };
    let (identifier, _) = create(
        &provider,
        &resource_id(QUEUE, "listed"),
        BTreeMap::from([("name".into(), Value::String("listed-queue".into()))]),
    );
    let list = list_simple_mq_queues(&SignedTransport::default(), &mock.endpoint()).unwrap();
    assert!(
        list.common_service_items
            .iter()
            .any(|item| item.id.to_string() == identifier.as_str()
                && item.status.queue_name == "listed-queue")
    );
}
