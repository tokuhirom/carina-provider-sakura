//! `sakura.eventbus.ProcessConfiguration`, `.Schedule` and `.Trigger`
//! lifecycles against sakumock.

mod support;

use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CarinaProvider, dispatch_create};
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const PROCESS: &str = "eventbus.ProcessConfiguration";
const SCHEDULE: &str = "eventbus.Schedule";
const TRIGGER: &str = "eventbus.Trigger";

fn eventbus() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("eventbus")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_eventbus_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn string(value: &str) -> Value {
    Value::String(value.into())
}

fn strings(values: &[&str]) -> Value {
    Value::StringList(values.iter().map(|value| value.to_string()).collect())
}

fn map(entries: &[(&str, Value)]) -> Value {
    Value::Map(
        entries
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect(),
    )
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

fn process_configuration(
    provider: &SakuraProvider<SignedTransport>,
) -> (ResourceId, AppliedIdentifier, BTreeMap<String, Value>) {
    let id = resource_id(PROCESS, "notify");
    let (identifier, attributes) = create(
        provider,
        &id,
        BTreeMap::from([
            ("name".into(), string("notify ops")),
            ("destination".into(), string("simplenotification")),
            (
                "parameters".into(),
                map(&[
                    ("group_id", string("123456789012")),
                    ("message", string("nightly job")),
                ]),
            ),
            ("sakura_access_token".into(), string("token")),
            ("sakura_access_token_secret".into(), string("secret")),
        ]),
    );
    (id, identifier, attributes)
}

#[test]
fn process_configuration_lifecycle() {
    let Some((_mock, provider)) = eventbus() else {
        return;
    };
    let (id, identifier, attributes) = process_configuration(&provider);
    assert_eq!(
        attributes["process_configuration_id"],
        string(identifier.as_str())
    );
    assert_eq!(attributes["destination"], string("simplenotification"));
    assert_eq!(
        attributes["parameters"],
        map(&[
            ("group_id", string("123456789012")),
            ("message", string("nightly job")),
        ])
    );
    // Credentials are never reported.
    assert!(!attributes.contains_key("sakura_access_token"));
    assert!(!attributes.contains_key("sakura_access_token_secret"));
    assert_eq!(read(&provider, &id, &identifier), Some(attributes.clone()));

    // Switch to SimpleMQ with its API key, and add tags.
    update(
        &provider,
        &id,
        &identifier,
        &attributes,
        vec![
            PatchOp::Replace {
                key: "destination".into(),
                value: string("simplemq"),
            },
            PatchOp::Replace {
                key: "parameters".into(),
                value: map(&[("queue_name", string("jobs")), ("content", string("run"))]),
            },
            PatchOp::Remove {
                key: "sakura_access_token".into(),
            },
            PatchOp::Remove {
                key: "sakura_access_token_secret".into(),
            },
            PatchOp::Add {
                key: "simplemq_api_key".into(),
                value: string("api-key"),
            },
            PatchOp::Add {
                key: "tags".into(),
                value: strings(&["jobs"]),
            },
        ],
    )
    .unwrap();
    let observed = read(&provider, &id, &identifier).unwrap();
    assert_eq!(observed["destination"], string("simplemq"));
    assert_eq!(observed["tags"], strings(&["jobs"]));

    // Removing the last tag clears the tags.
    update(
        &provider,
        &id,
        &identifier,
        &observed,
        vec![PatchOp::Remove { key: "tags".into() }],
    )
    .unwrap();
    assert!(
        !read(&provider, &id, &identifier)
            .unwrap()
            .contains_key("tags")
    );

    // Rotating a credential alone sends only set-secret.
    update(
        &provider,
        &id,
        &identifier,
        &observed,
        vec![PatchOp::Replace {
            key: "simplemq_api_key".into(),
            value: string("rotated"),
        }],
    )
    .unwrap();

    delete_twice(&provider, &id, &identifier);
}

#[test]
fn credentials_must_match_the_destination() {
    let Some((_mock, provider)) = eventbus() else {
        return;
    };
    let id = resource_id(PROCESS, "bad");
    let verdict = dispatch_create(
        &provider,
        &id,
        CreateRequest {
            resource: Resource {
                id: id.clone(),
                attributes: BTreeMap::from([
                    ("name".into(), string("bad")),
                    ("destination".into(), string("simplemq")),
                    ("parameters".into(), map(&[("queue_name", string("q"))])),
                    ("sakura_access_token".into(), string("token")),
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
fn schedule_and_trigger_lifecycle() {
    let Some((_mock, provider)) = eventbus() else {
        return;
    };
    let (process_id, process, _) = process_configuration(&provider);

    // Schedule: recurring, then switched to a crontab.
    let schedule_id = resource_id(SCHEDULE, "nightly");
    let (schedule, attributes) = create(
        &provider,
        &schedule_id,
        BTreeMap::from([
            ("name".into(), string("nightly")),
            ("process_configuration_id".into(), string(process.as_str())),
            ("starts_at".into(), Value::Int(1_700_000_000_000)),
            ("recurring_step".into(), Value::Int(1)),
            ("recurring_unit".into(), string("day")),
        ]),
    );
    assert_eq!(attributes["schedule_id"], string(schedule.as_str()));
    // The API returns StartsAt as a string; the attribute stays an int.
    assert_eq!(attributes["starts_at"], Value::Int(1_700_000_000_000));
    assert_eq!(attributes["recurring_unit"], string("day"));
    assert_eq!(
        read(&provider, &schedule_id, &schedule),
        Some(attributes.clone())
    );
    update(
        &provider,
        &schedule_id,
        &schedule,
        &attributes,
        vec![
            PatchOp::Remove {
                key: "recurring_step".into(),
            },
            PatchOp::Remove {
                key: "recurring_unit".into(),
            },
            PatchOp::Add {
                key: "crontab".into(),
                value: string("0 3 * * *"),
            },
        ],
    )
    .unwrap();
    let observed = read(&provider, &schedule_id, &schedule).unwrap();
    assert_eq!(observed["crontab"], string("0 3 * * *"));
    assert!(!observed.contains_key("recurring_step"));

    // Trigger with both condition operators.
    let trigger_id = resource_id(TRIGGER, "alerts");
    let condition = |key: &str, op: &str, values: &[&str]| {
        map(&[
            ("key", string(key)),
            ("op", string(op)),
            ("values", strings(values)),
        ])
    };
    let conditions = Value::List(vec![
        condition("region", "in", &["tk1", "is1"]),
        condition("level", "eq", &["error"]),
    ]);
    let (trigger, attributes) = create(
        &provider,
        &trigger_id,
        BTreeMap::from([
            ("name".into(), string("alerts")),
            ("process_configuration_id".into(), string(process.as_str())),
            ("source".into(), string("monitoring")),
            ("types".into(), strings(&["alert"])),
            ("conditions".into(), conditions.clone()),
        ]),
    );
    assert_eq!(attributes["trigger_id"], string(trigger.as_str()));
    assert_eq!(attributes["conditions"], conditions);
    assert_eq!(
        read(&provider, &trigger_id, &trigger),
        Some(attributes.clone())
    );
    update(
        &provider,
        &trigger_id,
        &trigger,
        &attributes,
        vec![
            PatchOp::Remove {
                key: "conditions".into(),
            },
            PatchOp::Remove {
                key: "types".into(),
            },
        ],
    )
    .unwrap();
    let observed = read(&provider, &trigger_id, &trigger).unwrap();
    assert!(!observed.contains_key("conditions"));
    assert!(!observed.contains_key("types"));

    // A schedule ID is not a trigger.
    let error = provider
        .read(&trigger_id, &schedule, ReadRequest)
        .unwrap_err();
    assert!(
        format!("{error:?}").starts_with("InvalidInput("),
        "{error:?}"
    );

    delete_twice(&provider, &trigger_id, &trigger);
    delete_twice(&provider, &schedule_id, &schedule);
    delete_twice(&provider, &process_id, &process);
}
