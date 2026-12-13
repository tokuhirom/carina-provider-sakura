//! `sakura.monitoring_suite.*` lifecycles against sakumock.

mod support;

use carina_plugin_sdk::CarinaProvider;
use carina_plugin_sdk::types::*;
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const LOG_STORAGE: &str = "monitoring_suite.LogStorage";
const METRIC_STORAGE: &str = "monitoring_suite.MetricStorage";
const TRACE_STORAGE: &str = "monitoring_suite.TraceStorage";
const LOG_ROUTING: &str = "monitoring_suite.LogRouting";
const METRIC_ROUTING: &str = "monitoring_suite.MetricRouting";

fn monitoring_suite() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("monitoringsuite")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_monitoring_suite_endpoint(mock.endpoint());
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
fn log_storage_and_routing_lifecycle() {
    let Some((_mock, provider)) = monitoring_suite() else {
        return;
    };

    // Schema defaults filled in, as Carina sends them; 90 days differs
    // from the API's own default, so the provider calls set-expire.
    let storage_id = resource_id(LOG_STORAGE, "app");
    let desired = attributes(&[
        ("name", string("app-logs")),
        ("is_system", Value::Bool(false)),
        ("classification", string("shared")),
        ("expire_day", Value::Int(90)),
    ]);
    let (storage, created) = create(&provider, &storage_id, desired.clone());
    assert_has(&created, &desired);
    assert_eq!(created["resource_id"], string(storage.as_str()));
    assert!(created.contains_key("ingester_address"));
    assert_eq!(
        read(&provider, &storage_id, &storage),
        Some(created.clone())
    );

    let updated = update(
        &provider,
        &storage_id,
        &storage,
        &created,
        vec![
            PatchOp::Replace {
                key: "name".into(),
                value: string("app"),
            },
            PatchOp::Replace {
                key: "expire_day".into(),
                value: Value::Int(30),
            },
        ],
    )
    .unwrap();
    assert_eq!(updated["name"], PersistedValue::from(string("app")));
    assert_eq!(updated["expire_day"], PersistedValue::Int(30));
    // The classification cannot change in place.
    assert!(
        update(
            &provider,
            &storage_id,
            &storage,
            &created,
            vec![PatchOp::Replace {
                key: "classification".into(),
                value: string("dedicated"),
            }],
        )
        .is_err()
    );

    let routing_id = resource_id(LOG_ROUTING, "app");
    let desired = attributes(&[
        ("log_storage_id", string(storage.as_str())),
        ("publisher_code", string("appliance")),
        ("variant", string("logs")),
        ("resource_id", string("113700000001")),
    ]);
    let (routing, created) = create(&provider, &routing_id, desired.clone());
    assert_has(&created, &desired);
    assert_eq!(created["routing_id"], string(routing.as_str()));
    assert_eq!(
        read(&provider, &routing_id, &routing),
        Some(created.clone())
    );
    let updated = update(
        &provider,
        &routing_id,
        &routing,
        &created,
        vec![PatchOp::Replace {
            key: "publisher_code".into(),
            value: string("otel"),
        }],
    )
    .unwrap();
    assert_eq!(
        updated["publisher_code"],
        PersistedValue::from(string("otel"))
    );

    delete_twice(&provider, &routing_id, &routing);
    delete_twice(&provider, &storage_id, &storage);
}

#[test]
fn metric_storage_and_routing_lifecycle() {
    let Some((_mock, provider)) = monitoring_suite() else {
        return;
    };
    let storage_id = resource_id(METRIC_STORAGE, "app");
    let desired = attributes(&[
        ("name", string("app-metrics")),
        ("is_system", Value::Bool(false)),
    ]);
    let (storage, created) = create(&provider, &storage_id, desired.clone());
    assert_has(&created, &desired);
    assert!(created.contains_key("endpoint_address"));
    assert_eq!(
        read(&provider, &storage_id, &storage),
        Some(created.clone())
    );
    let updated = update(
        &provider,
        &storage_id,
        &storage,
        &created,
        vec![PatchOp::Replace {
            key: "name".into(),
            value: string("metrics"),
        }],
    )
    .unwrap();
    assert_eq!(updated["name"], PersistedValue::from(string("metrics")));

    let routing_id = resource_id(METRIC_ROUTING, "app");
    let desired = attributes(&[
        ("metrics_storage_id", string(storage.as_str())),
        ("publisher_code", string("appliance")),
        ("variant", string("metrics")),
    ]);
    let (routing, created) = create(&provider, &routing_id, desired.clone());
    assert_has(&created, &desired);
    assert!(!created.contains_key("resource_id"));
    assert_eq!(
        read(&provider, &routing_id, &routing),
        Some(created.clone())
    );

    delete_twice(&provider, &routing_id, &routing);
    delete_twice(&provider, &storage_id, &storage);
}

#[test]
fn trace_storage_lifecycle() {
    let Some((_mock, provider)) = monitoring_suite() else {
        return;
    };
    let storage_id = resource_id(TRACE_STORAGE, "app");
    let desired = attributes(&[
        ("name", string("app-traces")),
        ("classification", string("shared")),
        ("retention_period_days", Value::Int(31)),
    ]);
    let (storage, created) = create(&provider, &storage_id, desired.clone());
    assert_has(&created, &desired);
    assert!(created.contains_key("ingester_address"));
    assert_eq!(
        read(&provider, &storage_id, &storage),
        Some(created.clone())
    );
    let updated = update(
        &provider,
        &storage_id,
        &storage,
        &created,
        vec![PatchOp::Replace {
            key: "retention_period_days".into(),
            value: Value::Int(7),
        }],
    )
    .unwrap();
    assert_eq!(updated["retention_period_days"], PersistedValue::Int(7));
    delete_twice(&provider, &storage_id, &storage);
}
