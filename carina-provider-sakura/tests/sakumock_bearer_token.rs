//! The provider block's `bearer_token` authorizes requests: the provider
//! is initialized with it and every request carries it.
//!
//! The production `BearerSender` registers the token with the Carina host
//! and sends over wasi:http; here a native sender plays that role. The host
//! path itself is covered by `e2e/tests/carina_host.rs`, and obtaining the
//! token from a service principal key by `cmd/carina-sakura`'s tests.

mod support;

use carina_plugin_sdk::CarinaProvider;
use carina_plugin_sdk::types::*;
use carina_provider_sakura::SakuraProvider;
use carina_provider_sakura::transport::{BearerSender, BearerTokenTransport, TransportError};
use http::{Request, Response};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::Sakumock;

/// Sends with a blocking client and records each `Authorization` value.
#[derive(Clone)]
struct RecordingSender {
    agent: ureq::Agent,
    sent: Arc<Mutex<Vec<String>>>,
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
        self.sent.lock().unwrap().push(value.clone());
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

fn sender() -> RecordingSender {
    RecordingSender {
        agent: ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .new_agent(),
        sent: Default::default(),
    }
}

#[test]
fn provider_block_token_authorizes_requests() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let sender = sender();
    let mut provider = SakuraProvider::with_transport(BearerTokenTransport::new(sender.clone()))
        .with_security_control_endpoint(mock.endpoint());
    let config = BTreeMap::from([(
        "bearer_token".to_string(),
        Value::String("issued-token".into()),
    )]);
    provider.validate_config(&config).unwrap();
    provider.initialize(&config).unwrap();

    let id = support::resource_id("security_control.Activation", "activation");
    let identifier = AppliedIdentifier::new("activation").unwrap();
    for _ in 0..2 {
        let outcome = provider.read(&id, &identifier, ReadRequest).unwrap();
        assert!(outcome.into_found().is_none());
    }
    assert_eq!(
        *sender.sent.lock().unwrap(),
        ["Bearer issued-token", "Bearer issued-token"]
    );
}

#[test]
fn requests_without_a_token_are_never_sent() {
    let sender = sender();
    let mut provider = SakuraProvider::with_transport(BearerTokenTransport::new(sender.clone()))
        .with_security_control_endpoint("http://127.0.0.1:9");
    provider.initialize(&BTreeMap::new()).unwrap();
    let id = support::resource_id("security_control.Activation", "activation");
    let identifier = AppliedIdentifier::new("activation").unwrap();
    assert!(provider.read(&id, &identifier, ReadRequest).is_err());
    assert!(sender.sent.lock().unwrap().is_empty());
}
