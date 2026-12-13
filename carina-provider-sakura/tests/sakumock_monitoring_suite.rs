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

const ALERT_PROJECT: &str = "monitoring_suite.AlertProject";
const ALERT_RULE: &str = "monitoring_suite.AlertRule";
const ALERT_LOG_MEASURE_RULE: &str = "monitoring_suite.AlertLogMeasureRule";
const ALERT_TARGET: &str = "monitoring_suite.AlertNotificationTarget";
const ALERT_ROUTING: &str = "monitoring_suite.AlertNotificationRouting";

fn label(name: &str, value: &str) -> Value {
    Value::Map(BTreeMap::from([
        ("name".to_string(), string(name)),
        ("value".to_string(), string(value)),
    ]))
}

#[test]
fn alert_lifecycle() {
    let Some((_mock, provider)) = monitoring_suite() else {
        return;
    };

    let project_id = resource_id(ALERT_PROJECT, "app");
    let desired = attributes(&[
        ("name", string("app-alerts")),
        ("description", string("alerts for app")),
    ]);
    let (project, created) = create(&provider, &project_id, desired.clone());
    assert_has(&created, &desired);
    assert_eq!(created["project_id"], string(project.as_str()));
    assert!(created.contains_key("created_at"));
    assert_eq!(
        read(&provider, &project_id, &project),
        Some(created.clone())
    );
    let updated = update(
        &provider,
        &project_id,
        &project,
        &created,
        vec![PatchOp::Remove {
            key: "description".into(),
        }],
    )
    .unwrap();
    assert!(!updated.contains_key("description"));

    let (storage, _) = create(
        &provider,
        &resource_id(METRIC_STORAGE, "alerts"),
        attributes(&[("name", string("m")), ("is_system", Value::Bool(false))]),
    );

    // Schema defaults filled in, as Carina sends them.
    let rule_id = resource_id(ALERT_RULE, "cpu");
    let desired = attributes(&[
        ("project_id", string(project.as_str())),
        ("metrics_storage_id", string(storage.as_str())),
        ("query", string("avg(cpu_usage)")),
        ("name", string("cpu")),
        ("enabled_warning", Value::Bool(true)),
        ("enabled_critical", Value::Bool(false)),
        ("threshold_warning", string(">80")),
        ("threshold_duration_warning", Value::Int(300)),
        ("threshold_duration_critical", Value::Int(0)),
    ]);
    let (rule, created) = create(&provider, &rule_id, desired.clone());
    assert_has(&created, &desired);
    assert!(rule.as_str().starts_with(&format!("{}/", project.as_str())));
    assert!(created.contains_key("rule_id"));
    assert_eq!(read(&provider, &rule_id, &rule), Some(created.clone()));
    let updated = update(
        &provider,
        &rule_id,
        &rule,
        &created,
        vec![PatchOp::Replace {
            key: "threshold_warning".into(),
            value: string(">70"),
        }],
    )
    .unwrap();
    assert_eq!(
        updated["threshold_warning"],
        PersistedValue::from(string(">70"))
    );
    // The project cannot change in place.
    assert!(
        update(
            &provider,
            &rule_id,
            &rule,
            &created,
            vec![PatchOp::Replace {
                key: "project_id".into(),
                value: string("1"),
            }],
        )
        .is_err()
    );

    let (logs, _) = create(
        &provider,
        &resource_id(LOG_STORAGE, "alerts"),
        attributes(&[
            ("name", string("l")),
            ("is_system", Value::Bool(false)),
            ("classification", string("shared")),
            ("expire_day", Value::Int(31)),
        ]),
    );
    let matcher = |field: &str, value: &str| {
        Value::Map(BTreeMap::from([
            ("type".to_string(), string("string")),
            ("field".to_string(), string(field)),
            ("operator".to_string(), string("like")),
            ("value".to_string(), string(value)),
            ("value_list".to_string(), Value::List(vec![])),
        ]))
    };
    let measure_id = resource_id(ALERT_LOG_MEASURE_RULE, "errors");
    let desired = attributes(&[
        ("project_id", string(project.as_str())),
        ("log_storage_id", string(logs.as_str())),
        ("metrics_storage_id", string(storage.as_str())),
        ("name", string("errors")),
        ("version", string("v1")),
        (
            "matchers",
            Value::List(vec![Value::Map(BTreeMap::from([
                ("type".to_string(), string("or")),
                (
                    "matchers".to_string(),
                    Value::List(vec![
                        matcher("log_name", "%error%"),
                        matcher("resource_type", "apprun"),
                    ]),
                ),
            ]))]),
        ),
    ]);
    let (measure, created) = create(&provider, &measure_id, desired.clone());
    assert_has(&created, &desired);
    assert!(created.contains_key("log_measure_rule_id"));
    assert_eq!(
        read(&provider, &measure_id, &measure),
        Some(created.clone())
    );
    let updated = update(
        &provider,
        &measure_id,
        &measure,
        &created,
        vec![PatchOp::Replace {
            key: "matchers".into(),
            value: Value::List(vec![matcher("log_name", "%warn%")]),
        }],
    )
    .unwrap();
    assert_eq!(
        updated["matchers"],
        PersistedValue::from(Value::List(vec![matcher("log_name", "%warn%")]))
    );

    let target_id = resource_id(ALERT_TARGET, "notice");
    let desired = attributes(&[
        ("project_id", string(project.as_str())),
        ("service_type", string("SAKURA_SIMPLE_NOTICE")),
        ("url", string("https://example.com/hook")),
        ("description", string("ops")),
    ]);
    let (target, created) = create(&provider, &target_id, desired.clone());
    assert_has(&created, &desired);
    let target_uid = created["notification_target_id"].clone();
    assert_eq!(read(&provider, &target_id, &target), Some(created.clone()));

    let routing_id = resource_id(ALERT_ROUTING, "all");
    let desired = attributes(&[
        ("project_id", string(project.as_str())),
        ("notification_target_id", target_uid),
        (
            "match_labels",
            Value::List(vec![label("severity", "critical")]),
        ),
        ("resend_interval_minutes", Value::Int(60)),
    ]);
    let (routing, created) = create(&provider, &routing_id, desired.clone());
    assert_has(&created, &desired);
    assert!(created.contains_key("order"));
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
            key: "match_labels".into(),
            value: Value::List(vec![]),
        }],
    )
    .unwrap();
    assert_eq!(updated["match_labels"], PersistedValue::List(vec![]));

    delete_twice(&provider, &routing_id, &routing);
    delete_twice(&provider, &target_id, &target);
    delete_twice(&provider, &rule_id, &rule);
    delete_twice(&provider, &measure_id, &measure);
    delete_twice(&provider, &project_id, &project);
}

#[test]
fn dashboard_lifecycle() {
    let Some((_mock, provider)) = monitoring_suite() else {
        return;
    };
    let dashboard_id = resource_id("monitoring_suite.Dashboard", "app");
    let desired = attributes(&[("name", string("app"))]);
    let (dashboard, created) = create(&provider, &dashboard_id, desired.clone());
    assert_has(&created, &desired);
    assert_eq!(created["dashboard_id"], string(dashboard.as_str()));
    assert_eq!(
        read(&provider, &dashboard_id, &dashboard),
        Some(created.clone())
    );
    let updated = update(
        &provider,
        &dashboard_id,
        &dashboard,
        &created,
        vec![PatchOp::Add {
            key: "description".into(),
            value: string("app metrics"),
        }],
    )
    .unwrap();
    assert_eq!(
        updated["description"],
        PersistedValue::from(string("app metrics"))
    );
    delete_twice(&provider, &dashboard_id, &dashboard);
}
