//! Service principal key authentication against sakumock: the provider
//! block's key is exchanged at sakumock's IAM token endpoint and the
//! issued token authorizes Security Control requests.
//!
//! The production `BearerSender` registers values with the Carina host and
//! sends over wasi:http; here a native sender plays that role. The host
//! path itself is covered by `e2e/tests/carina_host.rs`.

mod support;

use carina_plugin_sdk::CarinaProvider;
use carina_plugin_sdk::types::*;
use carina_provider_sakura::SakuraProvider;
use carina_provider_sakura::transport::{BearerSender, ServicePrincipalTransport, TransportError};
use http::{Request, Response};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::Sakumock;

const KEY: &str = include_str!("fixtures/test-sp-key.pem");

/// Sends with a blocking client and records each `Authorization` value.
#[derive(Clone)]
struct RecordingSender {
    agent: ureq::Agent,
    sent: Arc<Mutex<Vec<(String, String)>>>,
}

impl RecordingSender {
    fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .new_agent();
        Self {
            agent,
            sent: Default::default(),
        }
    }
}

impl BearerSender for RecordingSender {
    type Protected = String;

    fn protect(&self, value: String) -> Result<String, TransportError> {
        Ok(value)
    }

    fn send(
        &self,
        bearer: &String,
        mut request: Request<Vec<u8>>,
    ) -> Result<Response<Vec<u8>>, TransportError> {
        let value = format!("Bearer {bearer}");
        self.sent
            .lock()
            .unwrap()
            .push((request.uri().path().to_string(), value.clone()));
        request
            .headers_mut()
            .insert(http::header::AUTHORIZATION, value.parse().unwrap());
        let response = self
            .agent
            .run(request)
            .map_err(|error| TransportError::MaybeSent(error.to_string()))?;
        let (parts, mut body) = response.into_parts();
        let body = body
            .read_to_vec()
            .map_err(|error| TransportError::MaybeSent(error.to_string()))?;
        Ok(Response::from_parts(parts, body))
    }
}

fn credentials() -> BTreeMap<String, Value> {
    BTreeMap::from([
        (
            "service_principal_id".into(),
            Value::String("100000000001".into()),
        ),
        (
            "service_principal_key_kid".into(),
            Value::String("kid-1".into()),
        ),
        ("private_key".into(), Value::String(KEY.into())),
    ])
}

#[test]
fn provider_block_key_is_exchanged_for_a_bearer_token() {
    let Some(iam) = Sakumock::start_service("iam") else {
        return;
    };
    let Some(security_control) = Sakumock::start() else {
        return;
    };
    let sender = RecordingSender::new();
    let token_endpoint = format!("{}/service-principals/oauth2/token", iam.endpoint());
    let transport =
        ServicePrincipalTransport::new(sender.clone()).with_token_endpoint(&token_endpoint);
    let mut provider = SakuraProvider::with_transport(transport)
        .with_security_control_endpoint(security_control.endpoint());
    provider.validate_config(&credentials()).unwrap();
    provider.initialize(&credentials()).unwrap();

    let id = support::resource_id("security_control.Activation", "activation");
    let identifier = AppliedIdentifier::new("activation").unwrap();
    // Two reads: one token exchange, then the cached token twice.
    for _ in 0..2 {
        let outcome = provider.read(&id, &identifier, ReadRequest).unwrap();
        assert!(outcome.into_found().is_none());
    }

    let sent = sender.sent.lock().unwrap();
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert_eq!(sent[0].0, "/service-principals/oauth2/token");
    let token = &sent[1].1;
    assert!(token.starts_with("Bearer mock-access-token-"), "{token}");
    assert_eq!(&sent[2].1, token);
    assert!(sent[1].0.starts_with("/activation") || sent[1].0.contains("activation"));
}

#[test]
fn requests_without_a_key_are_never_sent() {
    let sender = RecordingSender::new();
    let mut provider =
        SakuraProvider::with_transport(ServicePrincipalTransport::new(sender.clone()))
            .with_security_control_endpoint("http://127.0.0.1:9");
    provider.initialize(&BTreeMap::new()).unwrap();
    let id = support::resource_id("security_control.Activation", "activation");
    let identifier = AppliedIdentifier::new("activation").unwrap();
    assert!(provider.read(&id, &identifier, ReadRequest).is_err());
    assert!(sender.sent.lock().unwrap().is_empty());
}
