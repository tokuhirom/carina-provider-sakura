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
