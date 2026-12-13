//! `sakura.apprun_shared.Application` lifecycle against sakumock.

mod support;

use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CarinaProvider, dispatch_create};
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const APPLICATION: &str = "apprun_shared.Application";

fn apprun() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("apprun")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_apprun_shared_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn string(value: &str) -> Value {
    Value::String(value.into())
}

fn map(entries: &[(&str, Value)]) -> Value {
    Value::Map(
        entries
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect(),
    )
}

fn component(image: &str, password: Option<&str>, secret: Option<&str>) -> Value {
    let mut registry = vec![
        ("image", string(image)),
        ("server", string("ghcr.io")),
        ("username", string("carina")),
    ];
    if let Some(password) = password {
        registry.push(("password", string(password)));
    }
    let mut secret_entry = vec![("key", string("API_TOKEN"))];
    if let Some(secret) = secret {
        secret_entry.push(("value", string(secret)));
    }
    map(&[
        ("name", string("web")),
        ("max_cpu", string("0.5")),
        ("max_memory", string("1Gi")),
        (
            "deploy_source",
            map(&[("container_registry", map(&registry))]),
        ),
        (
            "env",
            Value::List(vec![map(&[
                ("key", string("LOG_LEVEL")),
                ("value", string("info")),
            ])]),
        ),
        ("secret", Value::List(vec![map(&secret_entry)])),
        (
            "probe",
            map(&[(
                "http_get",
                map(&[("path", string("/healthz")), ("port", Value::Int(8080))]),
            )]),
        ),
    ])
}

fn desired(components: Value) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("name".to_string(), string("carina-web")),
        ("port".to_string(), Value::Int(8080)),
        ("timeout_seconds".to_string(), Value::Int(60)),
        ("min_scale".to_string(), Value::Int(0)),
        ("max_scale".to_string(), Value::Int(2)),
        ("scale_target_concurrency".to_string(), Value::Int(100)),
        ("components".to_string(), Value::List(vec![components])),
        (
            "packet_filter".to_string(),
            map(&[
                ("enabled", Value::Bool(true)),
                (
                    "settings",
                    Value::List(vec![map(&[
                        ("from_ip", string("192.0.2.0")),
                        ("from_ip_prefix_length", Value::Int(24)),
                    ])]),
                ),
            ]),
        ),
    ])
}

#[test]
fn application_lifecycle() {
    let Some((_mock, provider)) = apprun() else {
        return;
    };
    let id = resource_id(APPLICATION, "web");
    let (identifier, created) = create(
        &provider,
        &id,
        desired(component(
            "ghcr.io/carina/web:1",
            Some("pat-1"),
            Some("s3cret"),
        )),
    );
    assert_eq!(created["name"], string("carina-web"));
    assert_eq!(created["max_scale"], Value::Int(2));
    assert!(created.contains_key("public_url"));
    assert!(created.contains_key("application_id"));
    // Write-only values are not read back.
    let observed = component("ghcr.io/carina/web:1", None, None);
    assert_eq!(created["components"], Value::List(vec![observed.clone()]));
    assert_eq!(
        created["packet_filter"],
        desired(Value::Bool(false))["packet_filter"]
    );
    assert_eq!(read(&provider, &id, &identifier), Some(created.clone()));

    // Carina re-sends write-only values with every update.
    let next = component("ghcr.io/carina/web:2", Some("pat-2"), Some("s3cret-2"));
    let updated = update(
        &provider,
        &id,
        &identifier,
        &created,
        vec![
            PatchOp::Replace {
                key: "components".into(),
                value: Value::List(vec![next]),
            },
            PatchOp::Replace {
                key: "max_scale".into(),
                value: Value::Int(3),
            },
        ],
    )
    .unwrap();
    assert_eq!(updated["max_scale"], PersistedValue::from(Value::Int(3)));
    assert_eq!(
        updated["components"],
        PersistedValue::from(Value::List(vec![component(
            "ghcr.io/carina/web:2",
            None,
            None
        )]))
    );

    // Without components in the patch, the stored secret and password are
    // kept (sakumock rejects a secret without a value it has not stored).
    let state = read(&provider, &id, &identifier).unwrap();
    let updated = update(
        &provider,
        &id,
        &identifier,
        &state,
        vec![PatchOp::Replace {
            key: "timeout_seconds".into(),
            value: Value::Int(120),
        }],
    )
    .unwrap();
    assert_eq!(
        updated["timeout_seconds"],
        PersistedValue::from(Value::Int(120))
    );

    // Removing the packet filter turns it off.
    let state = read(&provider, &id, &identifier).unwrap();
    let updated = update(
        &provider,
        &id,
        &identifier,
        &state,
        vec![PatchOp::Remove {
            key: "packet_filter".into(),
        }],
    )
    .unwrap();
    assert!(!updated.contains_key("packet_filter"));

    let error = update(
        &provider,
        &id,
        &identifier,
        &state,
        vec![PatchOp::Replace {
            key: "name".into(),
            value: string("renamed"),
        }],
    )
    .unwrap_err();
    assert!(format!("{error:?}").contains("InvalidInput"), "{error:?}");

    for _ in 0..2 {
        provider
            .delete(&id, &identifier, DeleteRequest::default())
            .unwrap();
    }
    assert_eq!(read(&provider, &id, &identifier), None);
}

#[test]
fn invalid_components_are_rejected_before_any_request() {
    let Some((_mock, provider)) = apprun() else {
        return;
    };
    let id = resource_id(APPLICATION, "bad");
    let mut attributes = desired(component("ghcr.io/carina/web:1", None, Some("x")));
    attributes.insert("components".into(), Value::List(vec![]));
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
