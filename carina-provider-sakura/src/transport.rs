//! The HTTP seam between request construction and transmission.
//!
//! The provider builds *unsigned* requests and interprets responses. A
//! [`Transport`] owns everything that touches credentials: it attaches the
//! `Authorization` header and transmits the request. Keeping signing behind
//! this seam means request-building code never holds plaintext secrets, and
//! tests can drive the provider against sakumock with a transport that signs
//! with dummy credentials.
//!
//! In production the transport is [`BearerTokenTransport`]: it sends the
//! SAKURA Cloud access token from the provider block as a bearer token.
//! The `carina-sakura` wrapper obtains that token from a service principal
//! key (`docs/adr/0007-credentials-through-provider-block.md`).

use http::{Request, Response};
use std::fmt;
use std::sync::OnceLock;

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

    /// Receive the bearer token from the provider block.
    ///
    /// Called from `initialize`. Transports that sign with fixed test
    /// credentials ignore it.
    fn configure(&mut self, _token: Option<BearerToken>) {}
}

/// A SAKURA Cloud access token. Its `Debug` output never shows the value.
#[derive(Clone, PartialEq, Eq)]
pub struct BearerToken(String);

impl BearerToken {
    /// Wrap a token. Surrounding whitespace is dropped; an empty token is
    /// `None`.
    pub fn new(token: impl Into<String>) -> Option<Self> {
        let token = token.into().trim().to_string();
        (!token.is_empty()).then_some(Self(token))
    }

    /// The token itself, for a [`BearerSender`] to register.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for BearerToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BearerToken(<redacted>)")
    }
}

/// Sends requests carrying `Authorization: Bearer <value>`.
///
/// Inside the Carina host, a bearer value must first be registered with
/// the host as protected material, which redacts it from every diagnostic,
/// and only a registered value can authorize a request. `protect` performs
/// that registration; `send` attaches the protected value and transmits.
pub trait BearerSender {
    /// A bearer value the host knows about.
    type Protected;

    fn protect(&self, value: String) -> Result<Self::Protected, TransportError>;

    fn send(
        &self,
        bearer: &Self::Protected,
        request: Request<Vec<u8>>,
    ) -> Result<Response<Vec<u8>>, TransportError>;
}

/// The production transport: the provider block's access token as a
/// bearer token, registered with the host once, on first use.
///
/// The token cannot be refreshed here: the component never sees the
/// service principal key. A `401` therefore becomes an error that tells
/// the user to obtain a fresh token (run `carina` through `carina-sakura`
/// again).
pub struct BearerTokenTransport<S: BearerSender> {
    sender: S,
    token: Option<BearerToken>,
    protected: OnceLock<S::Protected>,
}

/// The message requests fail with when the provider block has no token.
pub const MISSING_CREDENTIALS: &str = "no SAKURA Cloud credentials: set `bearer_token` in \
     the `provider sakura` block, normally `bearer_token = env('SAKURA_BEARER_TOKEN')` \
     with carina started by `carina-sakura` (see the provider documentation, \
     Authentication)";

/// The message a `401` turns into.
pub const TOKEN_REJECTED: &str = "SAKURA Cloud rejected the access token (401); it may \
     have expired. Run carina through `carina-sakura` again to get a fresh token";

impl<S: BearerSender> BearerTokenTransport<S> {
    pub fn new(sender: S) -> Self {
        Self {
            sender,
            token: None,
            protected: OnceLock::new(),
        }
    }

    /// Set the token directly (normally it comes from [`Transport::configure`]).
    pub fn with_token(mut self, token: BearerToken) -> Self {
        self.configure(Some(token));
        self
    }

    fn protected(&self) -> Result<&S::Protected, TransportError> {
        if let Some(protected) = self.protected.get() {
            return Ok(protected);
        }
        let token = self
            .token
            .as_ref()
            .ok_or_else(|| TransportError::Unauthenticated(MISSING_CREDENTIALS.into()))?;
        let protected = self.sender.protect(token.expose().to_string())?;
        Ok(self.protected.get_or_init(|| protected))
    }
}

impl<S: BearerSender> Transport for BearerTokenTransport<S> {
    fn send(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, TransportError> {
        let response = self.sender.send(self.protected()?, request)?;
        if response.status() == http::StatusCode::UNAUTHORIZED {
            // The server did not act on the request.
            return Err(TransportError::Unauthenticated(TOKEN_REJECTED.into()));
        }
        Ok(response)
    }

    fn configure(&mut self, token: Option<BearerToken>) {
        self.token = token;
        self.protected = OnceLock::new();
    }
}

/// The production transport inside the Carina host.
#[cfg(target_arch = "wasm32")]
pub type HostTransport = BearerTokenTransport<WasiBearerSender>;

/// Native builds have no wasi:http; this transport never sends.
#[cfg(not(target_arch = "wasm32"))]
pub type HostTransport = BearerTokenTransport<UnavailableSender>;

impl Default for HostTransport {
    fn default() -> Self {
        Self::new(Default::default())
    }
}

/// Sends through the SDK's wasi:http transport, registering the bearer
/// value with the host first.
///
/// The SDK's only bearer material kind is named after GitHub tokens; it is
/// a generic `Authorization: Bearer` value whose only effect is redaction.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, Default)]
pub struct WasiBearerSender;

#[cfg(target_arch = "wasm32")]
impl BearerSender for WasiBearerSender {
    type Protected = carina_plugin_sdk::protected_material::RegisteredGithubToken;

    fn protect(&self, value: String) -> Result<Self::Protected, TransportError> {
        use carina_plugin_sdk::ProviderDiagnostics;
        use carina_plugin_sdk::protected_material::GithubTokenMaterial;
        ProviderDiagnostics::guest()
            .register_github_token(GithubTokenMaterial::new(value))
            .map_err(|error| TransportError::NotSent(error.to_string()))
    }

    fn send(
        &self,
        bearer: &Self::Protected,
        request: Request<Vec<u8>>,
    ) -> Result<Response<Vec<u8>>, TransportError> {
        use carina_plugin_sdk::wasi_http::{SendPhase, send_request};
        let registered = bearer
            .authorize(request)
            .map_err(|error| TransportError::NotSent(error.to_string()))?;
        send_request(registered).map_err(|failure| match failure.phase() {
            SendPhase::NotSent => TransportError::NotSent(format!("{failure:?}")),
            SendPhase::MaybeSent => TransportError::MaybeSent(format!("{failure:?}")),
        })
    }
}

/// The native stand-in for [`WasiBearerSender`]: it never sends.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct UnavailableSender;

#[cfg(not(target_arch = "wasm32"))]
impl BearerSender for UnavailableSender {
    type Protected = ();

    fn protect(&self, _value: String) -> Result<(), TransportError> {
        Ok(())
    }

    fn send(
        &self,
        _bearer: &(),
        _request: Request<Vec<u8>>,
    ) -> Result<Response<Vec<u8>>, TransportError> {
        Err(TransportError::NotSent(
            "wasi:http is only available inside the Carina host".into(),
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

/// The IAM endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_IAM_ENDPOINT: &str = "http://secure.sakura.ad.jp:18951/iam";

/// The Object Storage API root of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_OBJECT_STORAGE_ENDPOINT: &str =
    "http://secure.sakura.ad.jp:18951/objectstorage";

/// The API Gateway endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_APIGW_ENDPOINT: &str = "http://secure.sakura.ad.jp:18951/apigw";

/// The Monitoring Suite endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_MONITORING_SUITE_ENDPOINT: &str =
    "http://secure.sakura.ad.jp:18951/monitoringsuite";

/// The CloudHSM endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_CLOUDHSM_ENDPOINT: &str =
    "http://secure.sakura.ad.jp:18951/cloudhsm/is1b/api/cloud/1.1";
/// The Networking Suite endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_NETWORKING_SUITE_ENDPOINT: &str =
    "http://secure.sakura.ad.jp:18951/networking-suite";

/// The Add-on endpoint of the `sakumock-e2e` component.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_ADDON_ENDPOINT: &str = "http://secure.sakura.ad.jp:18951/addon";

/// Test-only transport for end-to-end tests of the built component.
///
/// **Never ship this.** It exists only with the `sakumock-e2e` feature,
/// which builds a separate component for the end-to-end tests. It is the
/// production [`HostTransport`]; only the provider's endpoints differ.
#[cfg(all(feature = "sakumock-e2e", target_arch = "wasm32"))]
#[derive(Default)]
pub struct SakumockE2eTransport(HostTransport);

#[cfg(all(feature = "sakumock-e2e", target_arch = "wasm32"))]
impl Transport for SakumockE2eTransport {
    fn send(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, TransportError> {
        self.0.send(request)
    }

    fn configure(&mut self, token: Option<BearerToken>) {
        self.0.configure(token);
    }
}
