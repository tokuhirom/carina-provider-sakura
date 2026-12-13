use super::*;
use carina_plugin_sdk::dispatch_create;
use transport::MISSING_CREDENTIALS;

#[test]
fn resource_schemas_validate() {
    let schemas = resource_schemas();
    let types: Vec<&str> = schemas
        .iter()
        .map(|schema| schema.as_schema().resource_type())
        .collect();
    assert_eq!(
        types,
        [
            "security_control.Activation",
            "security_control.EvaluationRule",
            "security_control.AutomatedAction",
            "simple_mq.Queue",
            "kms.Key",
            "secret_manager.Vault",
            "secret_manager.Secret",
        ]
    );
}

#[test]
fn activation_prevents_destroy_by_default() {
    assert!(
        schema::activation()
            .as_schema()
            .prevents_destroy_by_default()
    );
}

#[test]
fn requests_without_credentials_fail_without_being_sent() {
    let provider = SakuraProvider::default();
    let id = ResourceId {
        provider: PROVIDER_NAME.into(),
        resource_type: schema::ACTIVATION.into(),
        identity: "activation".into(),
    };
    let request = CreateRequest {
        resource: Resource {
            id: id.clone(),
            attributes: BTreeMap::from([(
                "service_principal_id".into(),
                Value::String("100".into()),
            )]),
            directives: Default::default(),
        },
    };
    // No key is configured, so nothing is sent and the verdict is NotCreated.
    let verdict = dispatch_create(&provider, &id, request).unwrap_err();
    assert!(
        format!("{verdict:?}").starts_with("NotCreated("),
        "{verdict:?}"
    );
    assert!(MISSING_CREDENTIALS.contains("service_principal_key_kid"));
}

#[test]
fn unknown_resource_types_are_rejected() {
    let provider = SakuraProvider::default();
    let id = ResourceId {
        provider: PROVIDER_NAME.into(),
        resource_type: "security_control.Nope".into(),
        identity: "x".into(),
    };
    let identifier = AppliedIdentifier::new("x").unwrap();
    assert!(provider.read(&id, &identifier, ReadRequest).is_err());
}

#[test]
fn activation_rejects_foreign_identifiers() {
    let provider = SakuraProvider::default();
    let id = ResourceId {
        provider: PROVIDER_NAME.into(),
        resource_type: schema::ACTIVATION.into(),
        identity: "activation".into(),
    };
    let identifier = AppliedIdentifier::new("other").unwrap();
    assert!(provider.read(&id, &identifier, ReadRequest).is_err());
}

#[test]
fn provider_config_declares_the_credential_attributes() {
    let config = SakuraProvider::default().provider_config_attribute_types();
    let names: Vec<&String> = config.parts().keys().collect();
    assert_eq!(
        names,
        [
            "private_key",
            "service_principal_id",
            "service_principal_key_kid"
        ]
    );
}

#[test]
fn validate_config_rejects_incomplete_and_bad_keys() {
    let provider = SakuraProvider::default();
    assert!(provider.validate_config(&BTreeMap::new()).is_ok());
    let bad = BTreeMap::from([
        (
            "service_principal_id".to_string(),
            Value::String("1".into()),
        ),
        (
            "service_principal_key_kid".to_string(),
            Value::String("k".into()),
        ),
        ("private_key".to_string(), Value::String("nope".into())),
    ]);
    assert!(provider.validate_config(&bad).is_err());
}

mod service_principal_transport {
    use crate::credentials::ServicePrincipalKey;
    use crate::transport::{BearerSender, ServicePrincipalTransport, Transport, TransportError};
    use http::{Request, Response};
    use std::sync::Mutex;

    const KEY: &str = include_str!("../tests/fixtures/test-sp-key.pem");

    /// Records what would have been sent and answers like the API.
    #[derive(Default)]
    struct FakeSender {
        log: Mutex<Vec<(String, String)>>,
        protected: Mutex<Vec<String>>,
        unauthorized_once: Mutex<bool>,
        tokens: Mutex<u32>,
    }

    impl BearerSender for &FakeSender {
        type Protected = String;

        fn protect(&self, value: String) -> Result<String, TransportError> {
            self.protected.lock().unwrap().push(value.clone());
            Ok(value)
        }

        fn send(
            &self,
            bearer: &String,
            request: Request<Vec<u8>>,
        ) -> Result<Response<Vec<u8>>, TransportError> {
            assert!(!request.headers().contains_key(http::header::AUTHORIZATION));
            let uri = request.uri().to_string();
            self.log.lock().unwrap().push((uri.clone(), bearer.clone()));
            if uri.ends_with("/oauth2/token") {
                let body = std::str::from_utf8(request.body()).unwrap();
                assert!(body.contains(&format!("assertion={bearer}")), "{body}");
                let mut tokens = self.tokens.lock().unwrap();
                *tokens += 1;
                return Ok(Response::new(
                    format!(r#"{{"access_token":"token-{tokens}","token_type":"Bearer","expires_in":3600}}"#)
                        .into_bytes(),
                ));
            }
            let mut unauthorized = self.unauthorized_once.lock().unwrap();
            if *unauthorized {
                *unauthorized = false;
                return Ok(Response::builder().status(401).body(Vec::new()).unwrap());
            }
            Ok(Response::new(b"{}".to_vec()))
        }
    }

    fn get() -> Request<Vec<u8>> {
        Request::get("https://secure.sakura.ad.jp/api")
            .body(Vec::new())
            .unwrap()
    }

    fn transport(sender: &FakeSender) -> ServicePrincipalTransport<&FakeSender> {
        let mut transport = ServicePrincipalTransport::new(sender)
            .with_token_endpoint("https://secure.sakura.ad.jp/iam/oauth2/token");
        transport.configure(Some(ServicePrincipalKey::new("1", "k", KEY).unwrap()));
        transport
    }

    #[test]
    fn exchanges_once_and_reuses_the_token() {
        let sender = FakeSender::default();
        let transport = transport(&sender);
        transport.send(get()).unwrap();
        transport.send(get()).unwrap();
        let log = sender.log.lock().unwrap();
        assert_eq!(log.len(), 3, "{log:?}");
        assert!(log[0].0.ends_with("/oauth2/token"));
        assert_eq!(
            log[0].1.split('.').count(),
            3,
            "the assertion is the bearer"
        );
        assert_eq!(log[1].1, "token-1");
        assert_eq!(log[2].1, "token-1");
        // Both the assertion and the access token were registered.
        assert_eq!(sender.protected.lock().unwrap().len(), 2);
    }

    #[test]
    fn refreshes_once_after_unauthorized() {
        let sender = FakeSender::default();
        let transport = transport(&sender);
        *sender.unauthorized_once.lock().unwrap() = true;
        let response = transport.send(get()).unwrap();
        assert_eq!(response.status(), 200);
        let log = sender.log.lock().unwrap();
        let bearers: Vec<&str> = log.iter().map(|(_, bearer)| bearer.as_str()).collect();
        assert_eq!(bearers[1], "token-1");
        assert_eq!(bearers[3], "token-2");
    }

    #[test]
    fn missing_key_is_unauthenticated_and_sends_nothing() {
        let sender = FakeSender::default();
        let transport = ServicePrincipalTransport::new(&sender);
        let error = transport.send(get()).unwrap_err();
        assert!(
            matches!(error, TransportError::Unauthenticated(_)),
            "{error:?}"
        );
        assert!(sender.log.lock().unwrap().is_empty());
    }
}
