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
const GROUP: &str = "apigw.Group";
const USER: &str = "apigw.User";
const DOMAIN: &str = "apigw.Domain";
const CERT: &str = "apigw.Cert";

const RSA_CERT: &str = include_str!("fixtures/apigw/rsa.crt");
const RSA_KEY: &str = include_str!("fixtures/apigw/rsa.key");
const EC_CERT: &str = include_str!("fixtures/apigw/ec.crt");
const EC_KEY: &str = include_str!("fixtures/apigw/ec.key");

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

fn map(entries: &[(&str, Value)]) -> Value {
    Value::Map(attributes(entries))
}

/// The API Gateway parts that routes need, for the authorization tests.
fn route_under_new_service(mock: &Sakumock, provider: &SakuraProvider<SignedTransport>) -> String {
    let plan = plan_id(mock);
    let (subscription, _) = create(
        provider,
        &resource_id(SUBSCRIPTION, "main"),
        attributes(&[("name", string("main")), ("plan_id", string(&plan))]),
    );
    let (service, _) = create(
        provider,
        &resource_id(SERVICE, "backend"),
        service(subscription.as_str(), "backend.example.com"),
    );
    service.as_str().to_string()
}

#[test]
fn groups_users_and_route_authorization() {
    let Some((mock, provider)) = apigw() else {
        return;
    };
    let service = route_under_new_service(&mock, &provider);

    let admins_id = resource_id(GROUP, "admins");
    let (admins, created) = create(
        &provider,
        &admins_id,
        attributes(&[("name", string("admins")), ("tags", strings(&["team"]))]),
    );
    assert_eq!(created["group_id"], string(admins.as_str()));
    assert_eq!(created["tags"], strings(&["team"]));
    assert_eq!(read(&provider, &admins_id, &admins), Some(created.clone()));
    let renamed = update(
        &provider,
        &admins_id,
        &admins,
        &created,
        vec![PatchOp::Replace {
            key: "name".into(),
            value: string("operators"),
        }],
    )
    .unwrap();
    assert_eq!(renamed["name"], PersistedValue::from(string("operators")));
    let readers_id = resource_id(GROUP, "readers");
    let (readers, _) = create(
        &provider,
        &readers_id,
        attributes(&[("name", string("readers"))]),
    );

    // A user with credentials in one group. Secrets are never read back.
    let user_id = resource_id(USER, "alice");
    let (user, created) = create(
        &provider,
        &user_id,
        attributes(&[
            ("name", string("alice")),
            ("custom_id", string("A-1")),
            ("group_ids", strings(&[admins.as_str()])),
            (
                "authentication",
                map(&[(
                    "basic_auth",
                    map(&[("username", string("alice")), ("password", string("pw1"))]),
                )]),
            ),
        ]),
    );
    assert_eq!(created["user_id"], string(user.as_str()));
    assert_eq!(created["custom_id"], string("A-1"));
    assert_eq!(created["group_ids"], strings(&[admins.as_str()]));
    assert_eq!(
        created["authentication"],
        map(&[("basic_auth", map(&[("username", string("alice"))]))])
    );
    assert_eq!(read(&provider, &user_id, &user), Some(created.clone()));

    // Move the user to the other group and add JWT credentials.
    let updated = update(
        &provider,
        &user_id,
        &user,
        &created,
        vec![
            PatchOp::Replace {
                key: "group_ids".into(),
                value: strings(&[readers.as_str()]),
            },
            PatchOp::Replace {
                key: "authentication".into(),
                value: map(&[
                    (
                        "basic_auth",
                        map(&[("username", string("alice")), ("password", string("pw2"))]),
                    ),
                    (
                        "jwt",
                        map(&[
                            ("key", string("alice-iss")),
                            ("secret", string("jwt-secret")),
                            ("algorithm", string("HS256")),
                        ]),
                    ),
                ]),
            },
        ],
    )
    .unwrap();
    assert_eq!(
        updated["group_ids"],
        PersistedValue::from(strings(&[readers.as_str()]))
    );
    assert_eq!(
        updated["authentication"],
        PersistedValue::from(map(&[
            ("basic_auth", map(&[("username", string("alice"))])),
            (
                "jwt",
                map(&[("key", string("alice-iss")), ("algorithm", string("HS256"))])
            ),
        ]))
    );
    // Credentials cannot be removed in place.
    let current = read(&provider, &user_id, &user).unwrap();
    assert!(
        update(
            &provider,
            &user_id,
            &user,
            &current,
            vec![PatchOp::Remove {
                key: "authentication".into(),
            }],
        )
        .is_err()
    );

    // A route that only the readers may call.
    let route_id = resource_id(ROUTE, "api");
    let mut desired = route(&service);
    desired.insert("authorized_group_ids".into(), strings(&[readers.as_str()]));
    let (route, created) = create(&provider, &route_id, desired);
    assert_eq!(
        created["authorized_group_ids"],
        strings(&[readers.as_str()])
    );
    assert_eq!(read(&provider, &route_id, &route), Some(created.clone()));
    let open = update(
        &provider,
        &route_id,
        &route,
        &created,
        vec![PatchOp::Remove {
            key: "authorized_group_ids".into(),
        }],
    )
    .unwrap();
    assert!(!open.contains_key("authorized_group_ids"));

    delete_twice(&provider, &route_id, &route);
    delete_twice(&provider, &user_id, &user);
    delete_twice(&provider, &readers_id, &readers);
    delete_twice(&provider, &admins_id, &admins);
}

fn pair(cert: &str, key: &str) -> Value {
    map(&[("cert", string(cert)), ("key", string(key))])
}

#[test]
fn domain_and_certificate_lifecycle() {
    let Some((_mock, provider)) = apigw() else {
        return;
    };

    // The PEM material is never read back: a pair shows as an empty block
    // with its expiry beside it.
    let cert_id = resource_id(CERT, "api");
    let (cert, created) = create(
        &provider,
        &cert_id,
        attributes(&[
            ("name", string("api-cert")),
            ("rsa", pair(RSA_CERT, RSA_KEY)),
        ]),
    );
    assert_eq!(created["certificate_id"], string(cert.as_str()));
    assert_eq!(created["rsa"], map(&[]));
    assert!(created.contains_key("rsa_expired_at"));
    assert!(!created.contains_key("ecdsa"));
    assert_eq!(read(&provider, &cert_id, &cert), Some(created.clone()));

    // Adding an ECDSA pair keeps the RSA one.
    let updated = update(
        &provider,
        &cert_id,
        &cert,
        &created,
        vec![PatchOp::Add {
            key: "ecdsa".into(),
            value: pair(EC_CERT, EC_KEY),
        }],
    )
    .unwrap();
    assert_eq!(updated["rsa"], PersistedValue::from(map(&[])));
    assert_eq!(updated["ecdsa"], PersistedValue::from(map(&[])));
    // A pair cannot be removed in place.
    let current = read(&provider, &cert_id, &cert).unwrap();
    assert!(
        update(
            &provider,
            &cert_id,
            &cert,
            &current,
            vec![PatchOp::Remove { key: "rsa".into() }],
        )
        .is_err()
    );

    let domain_id = resource_id(DOMAIN, "api");
    let (domain, created) = create(
        &provider,
        &domain_id,
        attributes(&[
            ("domain_name", string("api.example.com")),
            ("certificate_id", string(cert.as_str())),
        ]),
    );
    assert_eq!(created["domain_id"], string(domain.as_str()));
    assert_eq!(created["certificate_name"], string("api-cert"));
    assert_eq!(read(&provider, &domain_id, &domain), Some(created.clone()));
    let detached = update(
        &provider,
        &domain_id,
        &domain,
        &created,
        vec![PatchOp::Remove {
            key: "certificate_id".into(),
        }],
    )
    .unwrap();
    assert!(!detached.contains_key("certificate_id"));
    assert!(!detached.contains_key("certificate_name"));

    delete_twice(&provider, &domain_id, &domain);
    delete_twice(&provider, &cert_id, &cert);
}

#[test]
fn oidc_lifecycle() {
    let Some((mock, provider)) = apigw() else {
        return;
    };
    let plan = plan_id(&mock);

    // Schema defaults filled in, as Carina sends them.
    let oidc_id = resource_id("apigw.Oidc", "idp");
    let desired = attributes(&[
        ("name", string("idp")),
        ("authentication_methods", strings(&["accessToken"])),
        ("issuer", string("https://accounts.example.com")),
        ("client_id", string("client-id")),
        ("client_secret", string("client-secret")),
        ("scopes", strings(&["openid"])),
        ("hide_credentials", Value::Bool(false)),
        ("use_session", Value::Bool(false)),
    ]);
    let (oidc, created) = create(&provider, &oidc_id, desired.clone());
    for (key, value) in &desired {
        if key == "client_secret" {
            // Write-only: never read back.
            assert!(!created.contains_key(key));
        } else {
            assert_eq!(created.get(key), Some(value), "{key}");
        }
    }
    assert_eq!(created["oidc_id"], string(oidc.as_str()));
    assert_eq!(read(&provider, &oidc_id, &oidc), Some(created.clone()));

    // Carina re-sends the write-only secret with every change.
    let updated = update(
        &provider,
        &oidc_id,
        &oidc,
        &created,
        vec![
            PatchOp::Replace {
                key: "issuer".into(),
                value: string("https://login.example.com"),
            },
            PatchOp::Reassert {
                key: "client_secret".into(),
                value: string("client-secret"),
            },
        ],
    )
    .unwrap();
    assert_eq!(
        updated["issuer"],
        PersistedValue::from(string("https://login.example.com"))
    );
    // Without the secret the PUT cannot be built.
    assert!(
        update(
            &provider,
            &oidc_id,
            &oidc,
            &created,
            vec![PatchOp::Replace {
                key: "issuer".into(),
                value: string("https://other.example.com"),
            }],
        )
        .is_err()
    );

    // A service that authenticates with it.
    let (subscription, _) = create(
        &provider,
        &resource_id(SUBSCRIPTION, "oidc"),
        attributes(&[("name", string("oidc")), ("plan_id", string(&plan))]),
    );
    let service_id = resource_id(SERVICE, "oidc");
    let mut desired = service(subscription.as_str(), "oidc.example.com");
    desired.insert("authentication".into(), string("oidc"));
    desired.insert("oidc_id".into(), string(oidc.as_str()));
    let (service_identifier, created) = create(&provider, &service_id, desired);
    assert_eq!(created["oidc_id"], string(oidc.as_str()));
    assert_eq!(created["authentication"], string("oidc"));

    delete_twice(&provider, &service_id, &service_identifier);
    delete_twice(&provider, &oidc_id, &oidc);
}

#[test]
fn route_transformations() {
    let Some((mock, provider)) = apigw() else {
        return;
    };
    let service = route_under_new_service(&mock, &provider);
    let pair = |a: &str, b: &str, x: &str, y: &str| map(&[(a, string(x)), (b, string(y))]);
    let request = map(&[
        ("http_method", string("POST")),
        ("remove", map(&[("header_keys", strings(&["X-Debug"]))])),
        (
            "rename",
            map(&[(
                "query_params",
                Value::List(vec![pair("from", "to", "q", "query")]),
            )]),
        ),
        (
            "add",
            map(&[(
                "headers",
                Value::List(vec![pair("key", "value", "X-From", "gateway")]),
            )]),
        ),
    ]);
    let response = map(&[(
        "replace",
        map(&[
            ("if_status_code", Value::List(vec![Value::Int(500)])),
            ("body", string("{\"error\":\"internal\"}")),
        ]),
    )]);
    let route_id = resource_id(ROUTE, "transformed");
    let mut desired = route(&service);
    desired.insert("request_transformation".into(), request.clone());
    desired.insert("response_transformation".into(), response.clone());
    let (route, created) = create(&provider, &route_id, desired);
    assert_eq!(created["request_transformation"], request);
    assert_eq!(created["response_transformation"], response);
    assert_eq!(read(&provider, &route_id, &route), Some(created.clone()));

    let updated = update(
        &provider,
        &route_id,
        &route,
        &created,
        vec![PatchOp::Remove {
            key: "request_transformation".into(),
        }],
    )
    .unwrap();
    assert!(!updated.contains_key("request_transformation"));
    assert!(updated.contains_key("response_transformation"));

    delete_twice(&provider, &route_id, &route);
}
