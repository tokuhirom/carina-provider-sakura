//! Runtime support for the generated API clients in `generated/`.
//!
//! Generated methods describe a request with [`Call`]; this module builds
//! the unsigned `http::Request`, hands it to the [`Transport`], and maps the
//! response to the success type or an [`ApiError`].

use crate::transport::{Transport, TransportError};
use http::{Method, Request, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt;

/// An API error body.
///
/// The portal APIs answer with an RFC 7807 problem detail (`title`,
/// `detail`); the older `/cloud/1.1` APIs (SimpleMQ queues and other
/// common service items) with `error_code` and `error_msg`. Either shape
/// fills the fields it has.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub struct Problem {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub error_msg: Option<String>,
}

/// A failed API call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    /// The transport failed.
    Transport(TransportError),
    /// The API answered with a non-success status.
    Status {
        operation: &'static str,
        status: StatusCode,
        problem: Problem,
    },
    /// The request could not be encoded.
    Encode {
        operation: &'static str,
        reason: String,
    },
    /// A success response could not be decoded.
    Decode {
        operation: &'static str,
        reason: String,
    },
}

impl ApiError {
    /// Whether the server may have applied a mutation despite the error.
    ///
    /// Only a definite client error (4xx) proves the request was rejected.
    pub fn outcome_unknown(&self) -> bool {
        match self {
            Self::Transport(error) => error.maybe_sent(),
            Self::Status { status, .. } => !status.is_client_error(),
            Self::Encode { .. } => false,
            // The server accepted the request but its reply was unreadable.
            Self::Decode { .. } => true,
        }
    }

    /// Whether the API reported the resource as absent.
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::Status { status, .. } if *status == StatusCode::NOT_FOUND)
    }

    /// The HTTP status, when the API answered.
    pub fn status(&self) -> Option<StatusCode> {
        match self {
            Self::Status { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// The `operationId` that failed, when known.
    pub fn operation(&self) -> Option<&'static str> {
        match self {
            Self::Status { operation, .. }
            | Self::Encode { operation, .. }
            | Self::Decode { operation, .. } => Some(operation),
            Self::Transport(_) => None,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "SAKURA Cloud API: {error}"),
            Self::Status {
                operation,
                status,
                problem,
            } => {
                write!(f, "SAKURA Cloud API {operation} returned HTTP {status}")?;
                let title = problem.title.as_ref().or(problem.error_code.as_ref());
                let detail = problem.detail.as_ref().or(problem.error_msg.as_ref());
                match (title, detail) {
                    (Some(title), Some(detail)) => write!(f, ": {title} ({detail})"),
                    (Some(message), None) | (None, Some(message)) => write!(f, ": {message}"),
                    (None, None) => Ok(()),
                }
            }
            Self::Encode { operation, reason } => {
                write!(
                    f,
                    "failed to encode SAKURA Cloud {operation} request: {reason}"
                )
            }
            Self::Decode { operation, reason } => write!(
                f,
                "SAKURA Cloud API {operation} returned an invalid response: {reason}"
            ),
        }
    }
}

impl std::error::Error for ApiError {}

/// One request under construction.
pub struct Call<'a, T: ?Sized> {
    transport: &'a T,
    operation: &'static str,
    method: Method,
    url: String,
    query: Vec<(String, String)>,
    body: Option<Vec<u8>>,
}

impl<'a, T: Transport + ?Sized> Call<'a, T> {
    pub fn new(
        transport: &'a T,
        endpoint: &str,
        operation: &'static str,
        method: Method,
        path: String,
    ) -> Self {
        Self {
            transport,
            operation,
            method,
            url: format!("{endpoint}{path}"),
            query: Vec::new(),
            body: None,
        }
    }

    /// Append a query parameter. Values are serialized like JSON scalars
    /// (strings unquoted).
    pub fn query<V: Serialize + ?Sized>(&mut self, key: &str, value: &V) {
        let value = match serde_json::to_value(value) {
            Ok(serde_json::Value::String(text)) => text,
            Ok(other) => other.to_string(),
            Err(_) => return,
        };
        self.query.push((key.to_string(), value));
    }

    /// Set a JSON request body.
    pub fn json<B: Serialize + ?Sized>(&mut self, body: &B) -> Result<(), ApiError> {
        self.body = Some(serde_json::to_vec(body).map_err(|error| ApiError::Encode {
            operation: self.operation,
            reason: error.to_string(),
        })?);
        Ok(())
    }

    /// Send the request and decode a JSON success body.
    pub fn send_json<R: DeserializeOwned>(self) -> Result<R, ApiError> {
        let operation = self.operation;
        let body = self.send()?;
        serde_json::from_slice(&body).map_err(|error| ApiError::Decode {
            operation,
            reason: error.to_string(),
        })
    }

    /// Send the request and ignore the success body.
    pub fn send_empty(self) -> Result<(), ApiError> {
        self.send().map(|_| ())
    }

    fn send(self) -> Result<Vec<u8>, ApiError> {
        let operation = self.operation;
        let mut url = self.url;
        for (index, (key, value)) in self.query.iter().enumerate() {
            url.push(if index == 0 { '?' } else { '&' });
            url.push_str(&percent_encode(key));
            url.push('=');
            url.push_str(&percent_encode(value));
        }
        let mut request = Request::builder()
            .method(self.method)
            .uri(url)
            .header("Accept", "application/json")
            .header(
                "User-Agent",
                concat!("carina-provider-sakura/", env!("CARGO_PKG_VERSION")),
            );
        if self.body.is_some() {
            request = request.header("Content-Type", "application/json");
        }
        let request = request
            .body(self.body.unwrap_or_default())
            .map_err(|error| ApiError::Encode {
                operation,
                reason: error.to_string(),
            })?;
        let response = self.transport.send(request).map_err(ApiError::Transport)?;
        let status = response.status();
        if status.is_success() {
            return Ok(response.into_body());
        }
        let problem = serde_json::from_slice(response.body()).unwrap_or_default();
        Err(ApiError::Status {
            operation,
            status,
            problem,
        })
    }
}

/// Percent-encode a value for use as one path segment.
///
/// `.` is encoded too, so no value can form a `.` or `..` segment.
pub fn path_segment(value: &str) -> String {
    percent_encode(value).replace('.', "%2E")
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encoding_keeps_unreserved_bytes() {
        assert_eq!(percent_encode("server-no-public-ip"), "server-no-public-ip");
        assert_eq!(percent_encode("a/b c"), "a%2Fb%20c");
        assert_eq!(path_segment(".."), "%2E%2E");
    }
}
