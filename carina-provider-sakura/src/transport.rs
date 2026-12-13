//! The HTTP seam between request construction and transmission.
//!
//! The provider builds *unsigned* requests and interprets responses. A
//! [`Transport`] owns everything that touches credentials: it attaches the
//! `Authorization` header and transmits the request. Keeping signing behind
//! this seam means request-building code never holds plaintext secrets, and
//! tests can drive the provider against sakumock with a transport that signs
//! with dummy credentials.

use http::{Request, Response};
use std::fmt;

/// Why a transport could not produce a response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransportError {
    /// The request was definitely not transmitted.
    NotSent(String),
    /// The request may have reached the server; its outcome is unknown.
    MaybeSent(String),
    /// No authenticated transport is available in this runtime.
    Unauthenticated(String),
}

impl TransportError {
    /// Whether the server may have acted on the request.
    pub fn maybe_sent(&self) -> bool {
        matches!(self, Self::MaybeSent(_))
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotSent(reason) => write!(f, "request was not sent: {reason}"),
            Self::MaybeSent(reason) => write!(f, "request outcome is unknown: {reason}"),
            Self::Unauthenticated(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for TransportError {}

/// Signs and transmits an unsigned request.
pub trait Transport {
    fn send(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, TransportError>;
}

/// The transport used inside the Carina host.
///
/// The provider authenticates with SAKURA Cloud service principal keys
/// (`docs/adr/0002-service-principal-keys-only.md`). Carina's plugin SDK
/// only lets a provider transmit requests authorized by credential material
/// the host has registered for redaction, and at the pinned SDK revision
/// that material is limited to AWS sessions and GitHub bearer tokens. Until the SDK can register SAKURA Cloud
/// credentials, this transport refuses every request rather than sending
/// secrets the host cannot redact. See `docs/design.md`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HostTransport;

/// The message every request fails with in the Carina host.
pub const HOST_CREDENTIALS_UNSUPPORTED: &str = "SAKURA Cloud credentials cannot be registered with \
     the pinned Carina plugin SDK, so the provider cannot send authenticated requests yet";

impl Transport for HostTransport {
    fn send(&self, _request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, TransportError> {
        Err(TransportError::Unauthenticated(
            HOST_CREDENTIALS_UNSUPPORTED.into(),
        ))
    }
}

/// The `sakumock all` listener the `sakumock-e2e` component talks to.
///
/// The host's integration-test route maps this host and port to a local
/// sakumock (plain HTTP, loopback). The host is the component's only
/// declared egress host, so no egress change is needed. Each API is served
/// under its sakumock path prefix.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_ENDPOINT: &str = "http://secure.sakura.ad.jp:18951";

/// The Security Control endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_SECURITY_CONTROL_ENDPOINT: &str =
    "http://secure.sakura.ad.jp:18951/security-control";

/// The SimpleMQ queue endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_SIMPLE_MQ_QUEUE_ENDPOINT: &str = "http://secure.sakura.ad.jp:18951/simplemq";

/// The KMS endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_KMS_ENDPOINT: &str = "http://secure.sakura.ad.jp:18951/kms";

/// The Secret Manager endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_SECRETMANAGER_ENDPOINT: &str =
    "http://secure.sakura.ad.jp:18951/secretmanager";

/// The Simple Notification endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_SIMPLE_NOTIFICATION_ENDPOINT: &str =
    "http://secure.sakura.ad.jp:18951/simplenotification";

/// The EventBus endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_EVENTBUS_ENDPOINT: &str = "http://secure.sakura.ad.jp:18951/eventbus";

/// Test-only transport for end-to-end tests of the built component.
///
/// **Never ship this.** It exists only with the `sakumock-e2e` feature,
/// which builds a separate component for `tests/e2e_carina_host.rs`.
/// sakumock does not check credentials, but the SDK only transmits
/// requests authorized by registered material, so this registers a fixed
/// dummy bearer token (GitHub-token material is the only bearer kind the
/// SDK offers) and sends through the real wasi:http path. No SAKURA Cloud
/// secret is involved.
#[cfg(all(feature = "sakumock-e2e", target_arch = "wasm32"))]
#[derive(Debug, Default)]
pub struct SakumockE2eTransport;

#[cfg(all(feature = "sakumock-e2e", target_arch = "wasm32"))]
impl Transport for SakumockE2eTransport {
    fn send(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, TransportError> {
        use carina_plugin_sdk::ProviderDiagnostics;
        use carina_plugin_sdk::protected_material::GithubTokenMaterial;
        use carina_plugin_sdk::wasi_http::{SendPhase, send_request};

        let token = ProviderDiagnostics::guest()
            .register_github_token(GithubTokenMaterial::new("sakumock-e2e".into()))
            .map_err(|error| TransportError::NotSent(format!("{error:?}")))?;
        let registered = token
            .authorize(request)
            .map_err(|error| TransportError::NotSent(error.to_string()))?;
        send_request(registered).map_err(|failure| match failure.phase() {
            SendPhase::NotSent => TransportError::NotSent(format!("{failure:?}")),
            SendPhase::MaybeSent => TransportError::MaybeSent(format!("{failure:?}")),
        })
    }
}
