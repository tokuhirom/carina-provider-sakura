//! Shared harness for tests that run against a local sakumock.
//!
//! The harness starts a sakumock service on a free loopback port
//! and supplies a [`Transport`] that signs requests with sakumock's dummy
//! credentials, the role the Carina host plays in production.
//!
//! The sakumock binary is taken from `SAKUMOCK_BIN`, or `sakumock` on
//! `PATH`. Without either, tests are skipped, unless `SAKUMOCK_REQUIRED=1`
//! (set in CI), in which case they fail.

#![allow(dead_code)]

use base64::Engine;
use carina_plugin_sdk::protocol::types::CreateStep as WireCreateStep;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CarinaProvider, UpdateOutcome, dispatch_create};
use carina_provider_sakura::SakuraProvider;
use carina_provider_sakura::transport::{Transport, TransportError};
use http::{Request, Response};
use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The dummy credentials `sakumock env` prints.
const ACCESS_TOKEN: &str = "sakumock-access-token";
const ACCESS_TOKEN_SECRET: &str = "sakumock-access-token-secret";

/// Serializes sakumock start-up across parallel tests.
static START_LOCK: Mutex<()> = Mutex::new(());

/// A running sakumock service process.
pub struct Sakumock {
    child: Child,
    addr: SocketAddr,
}

impl Sakumock {
    /// Start `sakumock security-control`, or return `None` when sakumock is
    /// unavailable and not required.
    pub fn start() -> Option<Self> {
        Self::start_service("security-control")
    }

    /// Start one sakumock service (its subcommand name, for example
    /// `security-control`), or return `None` when sakumock is unavailable
    /// and not required.
    pub fn start_service(service: &str) -> Option<Self> {
        Self::start_service_with(service, &[])
    }

    /// Start one sakumock service with extra flags.
    pub fn start_service_with(service: &str, flags: &[&str]) -> Option<Self> {
        let Some(binary) = binary() else {
            if std::env::var("SAKUMOCK_REQUIRED").as_deref() == Ok("1") {
                panic!("SAKUMOCK_REQUIRED=1 but no sakumock binary was found");
            }
            eprintln!("skipping: set SAKUMOCK_BIN or put sakumock on PATH");
            return None;
        };
        // Tests run in parallel. Picking a free port and letting sakumock
        // bind it is not atomic, so two tests could pick the same port: the
        // loser's sakumock exits and its health check reaches the winner's
        // process, and both tests then share one mock. Hold a lock from
        // picking the port until the service answers, and retry when our
        // own process is not the one that answers.
        let _guard = START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for _ in 0..5 {
            let addr = free_port();
            let child = Command::new(&binary)
                .args([service, "--addr", &addr.to_string()])
                .args(flags)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("failed to start sakumock");
            let mut mock = Self { child, addr };
            mock.wait_ready();
            if mock.child.try_wait().expect("poll sakumock").is_none() {
                return Some(mock);
            }
        }
        panic!("sakumock could not bind a free port");
    }

    /// The endpoint of the service served by this process.
    pub fn endpoint(&self) -> String {
        format!("http://{}", self.addr)
    }

    fn wait_ready(&self) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if TcpStream::connect(self.addr).is_ok() {
                let health = SignedTransport::default().send(
                    Request::get(format!("{}/_sakumock/health", self.endpoint()))
                        .body(Vec::new())
                        .unwrap(),
                );
                if matches!(health, Ok(response) if response.status().is_success()) {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("sakumock did not become ready on {}", self.addr);
    }
}

impl Drop for Sakumock {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn binary() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("SAKUMOCK_BIN") {
        return Some(PathBuf::from(path));
    }
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join("sakumock"))
            .find(|candidate| candidate.is_file())
    })
}

fn free_port() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    listener.local_addr().unwrap()
}

/// Signs requests with HTTP Basic auth and sends them with a blocking client.
pub struct SignedTransport {
    agent: ureq::Agent,
}

impl Default for SignedTransport {
    fn default() -> Self {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .new_agent();
        Self { agent }
    }
}

impl Transport for SignedTransport {
    fn send(&self, mut request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, TransportError> {
        assert!(
            !request.headers().contains_key(http::header::AUTHORIZATION),
            "the provider must hand over unsigned requests"
        );
        let credentials = base64::engine::general_purpose::STANDARD
            .encode(format!("{ACCESS_TOKEN}:{ACCESS_TOKEN_SECRET}"));
        request.headers_mut().insert(
            http::header::AUTHORIZATION,
            format!("Basic {credentials}").parse().unwrap(),
        );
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

// -- Provider lifecycle helpers ----------------------------------------------

pub fn resource_id(resource_type: &str, identity: &str) -> ResourceId {
    ResourceId {
        provider: "sakura".into(),
        resource_type: resource_type.into(),
        identity: identity.into(),
    }
}

pub fn create(
    provider: &SakuraProvider<SignedTransport>,
    id: &ResourceId,
    attributes: BTreeMap<String, Value>,
) -> (AppliedIdentifier, BTreeMap<String, Value>) {
    let step = dispatch_create(
        provider,
        id,
        CreateRequest {
            resource: Resource {
                id: id.clone(),
                attributes,
                directives: Default::default(),
            },
        },
    )
    .unwrap();
    let WireCreateStep::Success {
        identifier,
        attributes,
    } = step
    else {
        panic!("expected a successful create, got {step:?}");
    };
    (identifier, attributes)
}

pub fn read(
    provider: &SakuraProvider<SignedTransport>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Option<BTreeMap<String, Value>> {
    provider
        .read(id, identifier, ReadRequest)
        .unwrap()
        .into_found()
        .map(|state| state.attributes)
}

pub fn update(
    provider: &SakuraProvider<SignedTransport>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    from: &BTreeMap<String, Value>,
    ops: Vec<PatchOp>,
) -> Result<BTreeMap<String, PersistedValue>, ProviderError> {
    let outcome = provider.update(
        id,
        identifier,
        UpdateRequest {
            from: PersistedState {
                id: id.clone(),
                identifier: Some(identifier.as_str().into()),
                attributes: from
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone().into()))
                    .collect(),
                exists: true,
            },
            patch: UpdatePatch { ops },
        },
    )?;
    let UpdateOutcome::Done(carina_plugin_sdk::types::UpdateOutcome::Success { state }) = outcome
    else {
        panic!("expected a successful update");
    };
    Ok(state.attributes)
}
