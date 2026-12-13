//! `sakura.apigw.*` lifecycles against sakumock.

mod support;

use carina_plugin_sdk::CarinaProvider;
use carina_plugin_sdk::types::*;
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport, create, read, resource_id, update};

const SUBSCRIPTION: &str = "apigw.Subscription";
const SERVICE: &str = "apigw.Service";
const ROUTE: &str = "apigw.Route";

fn apigw() -> Option<(Sakumock, SakuraProvider<SignedTransport>)> {
    let mock = Sakumock::start_service("apigw")?;
    let provider = SakuraProvider::with_transport(SignedTransport::default())
        .with_apigw_endpoint(mock.endpoint());
    Some((mock, provider))
}

fn plan_id(mock: &Sakumock) -> String {
    let transport = SignedTransport::default();
    let endpoint = mock.endpoint();
    let plans = carina_provider_sakura::apigw::Client::new(&transport, &endpoint)
        .get_plans()
        .unwrap();
    let json = serde_json::to_value(&plans).unwrap();
    json["apigw"]["plans"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn string(value: &str) -> Value {
    Value::String(value.into())
}

fn strings(values: &[&str]) -> Value {
    Value::List(values.iter().map(|v| string(v)).collect())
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

/// Service attributes as Carina sends them, defaults filled in.
fn service(subscription: &str, host: &str) -> BTreeMap<String, Value> {
    attributes(&[
        ("subscription_id", string(subscription)),
        ("name", string("backend")),
        ("protocol", string("https")),
        ("host", string(host)),
        ("port", Value::Int(443)),
        ("path", string("/")),
        ("retries", Value::Int(5)),
        ("connect_timeout", Value::Int(60000)),
        ("write_timeout", Value::Int(60000)),
        ("read_timeout", Value::Int(60000)),
        ("authentication", string("none")),
        (
            "cors_config",
            Value::Map(BTreeMap::from([
                (
                    "access_control_allow_origins".to_string(),
                    string("https://example.com"),
                ),
                ("credentials".to_string(), Value::Bool(true)),
            ])),
        ),
    ])
}

fn route(service: &str) -> BTreeMap<String, Value> {
    attributes(&[
        ("service_id", string(service)),
        ("name", string("api")),
        ("protocols", string("https")),
        ("path", string("/api")),
        ("methods", strings(&["GET", "POST"])),
        ("https_redirect_status_code", Value::Int(426)),
        ("regex_priority", Value::Int(0)),
        ("strip_path", Value::Bool(true)),
        ("preserve_host", Value::Bool(false)),
        ("request_buffering", Value::Bool(true)),
        ("response_buffering", Value::Bool(true)),
        (
            "ip_restriction",
            Value::Map(BTreeMap::from([
                ("restricted_by".to_string(), string("allowIps")),
                ("ips".to_string(), strings(&["192.0.2.10"])),
            ])),
        ),
    ])
}

#[test]
fn subscription_service_and_route_lifecycle() {
    let Some((mock, provider)) = apigw() else {
        return;
    };
    let plan = plan_id(&mock);

    let subscription_id = resource_id(SUBSCRIPTION, "main");
    let (subscription, created) = create(
        &provider,
        &subscription_id,
        attributes(&[("name", string("main")), ("plan_id", string(&plan))]),
    );
    assert_eq!(created["plan_id"], string(&plan));
    assert_eq!(created["subscription_id"], string(subscription.as_str()));
    assert_eq!(
        read(&provider, &subscription_id, &subscription),
        Some(created.clone())
    );
    let renamed = update(
        &provider,
        &subscription_id,
        &subscription,
        &created,
        vec![PatchOp::Replace {
            key: "name".into(),
            value: string("primary"),
        }],
    )
    .unwrap();
    assert_eq!(renamed["name"], PersistedValue::from(string("primary")));

    // A second subscription with the same name is refused: the create
    // response has no ID, so names must tell subscriptions apart.
    let duplicate = carina_plugin_sdk::dispatch_create(
        &provider,
        &resource_id(SUBSCRIPTION, "dup"),
        CreateRequest {
            resource: Resource {
                id: resource_id(SUBSCRIPTION, "dup"),
                attributes: attributes(&[("name", string("primary")), ("plan_id", string(&plan))]),
                directives: Default::default(),
            },
        },
    )
    .unwrap_err();
    assert!(
        format!("{duplicate:?}").starts_with("NotCreated(InvalidInput("),
        "{duplicate:?}"
    );

    let service_id = resource_id(SERVICE, "backend");
    let desired = service(subscription.as_str(), "backend.example.com");
    let (service_identifier, created) = create(&provider, &service_id, desired.clone());
    for (key, value) in &desired {
        assert_eq!(created.get(key), Some(value), "{key}");
    }
    assert!(created.contains_key("route_host"));
    assert_eq!(
        read(&provider, &service_id, &service_identifier),
        Some(created.clone())
    );
    let updated = update(
        &provider,
        &service_id,
        &service_identifier,
        &created,
        vec![PatchOp::Replace {
            key: "host".into(),
            value: string("api.example.com"),
        }],
    )
    .unwrap();
    assert_eq!(
        updated["host"],
        PersistedValue::from(string("api.example.com"))
    );

    let route_id = resource_id(ROUTE, "api");
    let desired = route(service_identifier.as_str());
    let (route_identifier, created) = create(&provider, &route_id, desired.clone());
    assert!(
        route_identifier
            .as_str()
            .starts_with(&format!("{}/", service_identifier.as_str()))
    );
    for (key, value) in &desired {
        assert_eq!(created.get(key), Some(value), "{key}");
    }
    assert_eq!(
        read(&provider, &route_id, &route_identifier),
        Some(created.clone())
    );
    let updated = update(
        &provider,
        &route_id,
        &route_identifier,
        &created,
        vec![
            PatchOp::Replace {
                key: "methods".into(),
                value: strings(&["GET"]),
            },
            PatchOp::Remove {
                key: "ip_restriction".into(),
            },
        ],
    )
    .unwrap();
    assert_eq!(updated["methods"], PersistedValue::from(strings(&["GET"])));
    assert!(!updated.contains_key("ip_restriction"));

    delete_twice(&provider, &route_id, &route_identifier);
    delete_twice(&provider, &service_id, &service_identifier);
    delete_twice(&provider, &subscription_id, &subscription);
}
