//! The HTTP seam between request construction and transmission.
//!
//! The provider builds *unsigned* requests and interprets responses. A
//! [`Transport`] owns everything that touches credentials: it attaches the
//! `Authorization` header and transmits the request. Keeping signing behind
//! this seam means request-building code never holds plaintext secrets, and
//! tests can drive the provider against sakumock with a transport that signs
//! with dummy credentials.
//!
//! In production the transport is [`ServicePrincipalTransport`], which
//! exchanges the provider block's service principal key for a bearer token
//! (`docs/adr/0007-credentials-through-provider-block.md`).

use crate::credentials::{
    DEFAULT_TOKEN_ENDPOINT, ServicePrincipalKey, parse_token_response, token_request,
};
use http::{Request, Response};
use std::fmt;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

    /// Receive the service principal key from the provider block.
    ///
    /// Called from `initialize`. Transports that sign with fixed test
    /// credentials ignore it.
    fn configure(&mut self, _key: Option<ServicePrincipalKey>) {}
}

/// Sends requests carrying `Authorization: Bearer <value>`.
///
/// Inside the Carina host, a bearer value must first be registered with
/// the host as protected material, which redacts it from every diagnostic,
/// and only a registered value can authorize a request. `protect` performs
/// that registration; `send` attaches the protected value and transmits.
pub trait BearerSender {
    /// A bearer value the host knows about.
    type Protected: Clone;

    fn protect(&self, value: String) -> Result<Self::Protected, TransportError>;

    fn send(
        &self,
        bearer: &Self::Protected,
        request: Request<Vec<u8>>,
    ) -> Result<Response<Vec<u8>>, TransportError>;
}

/// Refresh a token this long before the token endpoint says it expires.
const TOKEN_REFRESH_MARGIN: Duration = Duration::from_secs(60);

/// The production transport: service principal key authentication.
///
/// On the first request it signs an RFC 7523 assertion with the key from
/// the provider block, exchanges it at the IAM token endpoint for an
/// access token, and sends every API request with that bearer token. The
/// token is cached until shortly before it expires, and refreshed once if
/// the API answers `401`.
///
/// The SDK can only send a request authorized by a registered bearer
/// value, so the token request itself carries the (registered) assertion
/// as a bearer token as well as in its form body. See `docs/design.md`.
pub struct ServicePrincipalTransport<S: BearerSender> {
    sender: S,
    token_endpoint: String,
    key: Option<ServicePrincipalKey>,
    cache: Mutex<Option<CachedToken<S::Protected>>>,
}

struct CachedToken<P> {
    bearer: P,
    refresh_at: Instant,
}

/// The message requests fail with when the provider block has no key.
pub const MISSING_CREDENTIALS: &str = "no SAKURA Cloud credentials: set service_principal_id, \
     service_principal_key_kid and private_key in the `provider sakura` block \
     (see the provider documentation, Authentication)";

impl<S: BearerSender> ServicePrincipalTransport<S> {
    pub fn new(sender: S) -> Self {
        Self {
            sender,
            token_endpoint: DEFAULT_TOKEN_ENDPOINT.into(),
            key: None,
            cache: Mutex::new(None),
        }
    }

    /// Override the IAM token endpoint (tests point it at sakumock).
    pub fn with_token_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.token_endpoint = endpoint.into();
        self
    }

    /// Set the key directly (normally it comes from [`Transport::configure`]).
    pub fn with_key(mut self, key: ServicePrincipalKey) -> Self {
        self.key = Some(key);
        self
    }

    fn bearer(&self, refresh: bool) -> Result<S::Protected, TransportError> {
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if !refresh
            && let Some(cached) = cache.as_ref()
            && Instant::now() < cached.refresh_at
        {
            return Ok(cached.bearer.clone());
        }
        let key = self
            .key
            .as_ref()
            .ok_or_else(|| TransportError::Unauthenticated(MISSING_CREDENTIALS.into()))?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| TransportError::NotSent("the system clock is before 1970".into()))?
            .as_secs();
        let assertion = key.assertion(&self.token_endpoint, now);
        let protected_assertion = self.sender.protect(assertion.clone())?;
        let requested = Instant::now();
        let response = self
            .sender
            .send(
                &protected_assertion,
                token_request(&self.token_endpoint, &assertion),
            )
            // Whatever happened to the token request, the API request was
            // not sent.
            .map_err(|error| TransportError::NotSent(format!("token request failed: {error}")))?;
        let token = parse_token_response(&response)
            .map_err(|error| TransportError::Unauthenticated(error.to_string()))?;
        let lifetime = token.expires_in.saturating_sub(TOKEN_REFRESH_MARGIN);
        let bearer = self.sender.protect(token.token)?;
        *cache = Some(CachedToken {
            bearer: bearer.clone(),
            refresh_at: requested + lifetime,
        });
        Ok(bearer)
    }
}

impl<S: BearerSender> Transport for ServicePrincipalTransport<S> {
    fn send(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, TransportError> {
        let bearer = self.bearer(false)?;
        // Keep a copy for a single retry after `401`: the server did not
        // act on an unauthenticated request.
        let retry = clone_request(&request);
        let response = self.sender.send(&bearer, request)?;
        if response.status() != http::StatusCode::UNAUTHORIZED {
            return Ok(response);
        }
        let bearer = self.bearer(true)?;
        self.sender.send(&bearer, retry)
    }

    fn configure(&mut self, key: Option<ServicePrincipalKey>) {
        self.key = key;
        *self
            .cache
            .get_mut()
            .unwrap_or_else(|poison| poison.into_inner()) = None;
    }
}

fn clone_request(request: &Request<Vec<u8>>) -> Request<Vec<u8>> {
    let mut copy = Request::new(request.body().clone());
    *copy.method_mut() = request.method().clone();
    *copy.uri_mut() = request.uri().clone();
    *copy.version_mut() = request.version();
    *copy.headers_mut() = request.headers().clone();
    copy
}

/// The production transport inside the Carina host.
#[cfg(target_arch = "wasm32")]
pub type HostTransport = ServicePrincipalTransport<WasiBearerSender>;

/// Native builds have no wasi:http; this transport never sends.
#[cfg(not(target_arch = "wasm32"))]
pub type HostTransport = ServicePrincipalTransport<UnavailableSender>;

impl Default for HostTransport {
    fn default() -> Self {
        Self::new(Default::default())
    }
}

/// Sends through the SDK's wasi:http transport, registering every bearer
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

/// The IAM token endpoint of the `sakumock-e2e` component.
///
/// The `sakumock-e2e` component ships the production [`HostTransport`]
/// with only its endpoints moved to sakumock, so the end-to-end test
/// drives the real key signing, token exchange and registration path.
/// sakumock's token endpoint issues a token for any assertion.
#[cfg(feature = "sakumock-e2e")]
pub const SAKUMOCK_E2E_TOKEN_ENDPOINT: &str =
    "http://secure.sakura.ad.jp:18951/iam/service-principals/oauth2/token";

/// Test-only transport for end-to-end tests of the built component.
///
/// **Never ship this.** It exists only with the `sakumock-e2e` feature,
/// which builds a separate component for the end-to-end tests. It is the
/// production [`HostTransport`] with the token endpoint moved to sakumock.
#[cfg(all(feature = "sakumock-e2e", target_arch = "wasm32"))]
pub struct SakumockE2eTransport(HostTransport);

#[cfg(all(feature = "sakumock-e2e", target_arch = "wasm32"))]
impl Default for SakumockE2eTransport {
    fn default() -> Self {
        Self(HostTransport::default().with_token_endpoint(SAKUMOCK_E2E_TOKEN_ENDPOINT))
    }
}

#[cfg(all(feature = "sakumock-e2e", target_arch = "wasm32"))]
impl Transport for SakumockE2eTransport {
    fn send(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, TransportError> {
        self.0.send(request)
    }

    fn configure(&mut self, key: Option<ServicePrincipalKey>) {
        self.0.configure(key);
    }
}
