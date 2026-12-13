//! A typed client for the Security Control API.
//!
//! The client only builds unsigned requests and decodes responses; the
//! [`Transport`] signs and sends them.

use super::model::*;
use crate::transport::{Transport, TransportError};
use http::{Method, Request, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt;

/// The production Security Control endpoint (`servers[0].url` of the spec).
pub const DEFAULT_ENDPOINT: &str =
    "https://secure.sakura.ad.jp/cloud/zone/is1a/api/securitycontrol/1.0";

/// The environment variable that overrides the endpoint.
///
/// It is the variable the SAKURA Cloud SDKs and `sakumock env` use, so a
/// sakumock dotenv works unchanged.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_SECURITY_CONTROL";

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

    /// The operation that failed, when known.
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
            Self::Transport(error) => write!(f, "Security Control API: {error}"),
            Self::Status {
                operation,
                status,
                problem,
            } => {
                write!(f, "Security Control API {operation} returned HTTP {status}")?;
                match (&problem.title, &problem.detail) {
                    (Some(title), Some(detail)) => write!(f, ": {title} ({detail})"),
                    (Some(message), None) | (None, Some(message)) => write!(f, ": {message}"),
                    (None, None) => Ok(()),
                }
            }
            Self::Encode { operation, reason } => {
                write!(
                    f,
                    "failed to encode Security Control {operation} request: {reason}"
                )
            }
            Self::Decode { operation, reason } => write!(
                f,
                "Security Control API {operation} returned an invalid response: {reason}"
            ),
        }
    }
}

impl std::error::Error for ApiError {}

/// Security Control API client over a [`Transport`].
pub struct SecurityControlClient<'a, T: ?Sized> {
    transport: &'a T,
    endpoint: &'a str,
}

impl<'a, T: Transport + ?Sized> SecurityControlClient<'a, T> {
    pub fn new(transport: &'a T, endpoint: &'a str) -> Self {
        Self {
            transport,
            endpoint: endpoint.trim_end_matches('/'),
        }
    }

    pub fn create_activation(
        &self,
        input: &ActivationCreateInput,
    ) -> Result<ActivationOutput, ApiError> {
        self.call("createActivation", Method::POST, "/activation", Some(input))
    }

    pub fn read_activation(&self) -> Result<ActivationOutput, ApiError> {
        self.call::<(), _>("getActivation", Method::GET, "/activation", None)
    }

    pub fn update_activation(
        &self,
        input: &ActivationUpdateInput,
    ) -> Result<ActivationOutput, ApiError> {
        self.call("updateActivation", Method::PUT, "/activation", Some(input))
    }

    pub fn read_evaluation_rule(&self, rule_id: &str) -> Result<EvaluationRule, ApiError> {
        let path = format!("/evaluation_rules/{}", path_segment(rule_id));
        self.call::<(), _>("getEvaluationRule", Method::GET, &path, None)
    }

    pub fn update_evaluation_rule(
        &self,
        input: &EvaluationRuleInput,
    ) -> Result<EvaluationRule, ApiError> {
        let path = format!(
            "/evaluation_rules/{}",
            path_segment(&input.rule.evaluation_rule_id)
        );
        self.call("updateEvaluationRule", Method::PUT, &path, Some(input))
    }

    pub fn list_evaluation_rules(&self) -> Result<Vec<EvaluationRule>, ApiError> {
        self.list("listEvaluationRules", "/evaluation_rules")
    }

    pub fn create_automated_action(
        &self,
        input: &AutomatedActionInput,
    ) -> Result<AutomatedActionOutput, ApiError> {
        self.call(
            "createAutomatedAction",
            Method::POST,
            "/automated_actions",
            Some(input),
        )
    }

    pub fn read_automated_action(&self, id: &str) -> Result<AutomatedActionOutput, ApiError> {
        let path = format!("/automated_actions/{}", path_segment(id));
        self.call::<(), _>("getAutomatedAction", Method::GET, &path, None)
    }

    pub fn update_automated_action(
        &self,
        id: &str,
        input: &AutomatedActionInput,
    ) -> Result<AutomatedActionOutput, ApiError> {
        let path = format!("/automated_actions/{}", path_segment(id));
        self.call("updateAutomatedAction", Method::PUT, &path, Some(input))
    }

    pub fn delete_automated_action(&self, id: &str) -> Result<(), ApiError> {
        let path = format!("/automated_actions/{}", path_segment(id));
        self.send::<()>("deleteAutomatedAction", Method::DELETE, &path, None)
            .map(|_| ())
    }

    pub fn list_automated_actions(&self) -> Result<Vec<AutomatedActionOutput>, ApiError> {
        self.list("listAutomatedActions", "/automated_actions")
    }

    fn list<R: DeserializeOwned>(
        &self,
        operation: &'static str,
        path: &str,
    ) -> Result<Vec<R>, ApiError> {
        let mut items = Vec::new();
        let mut next: Option<String> = None;
        loop {
            let page_path = match &next {
                None => format!("{path}?page_size=100"),
                Some(token) => format!("{path}?page_size=100&next={}", query_value(token)),
            };
            let page: Page<R> = self.call::<(), _>(operation, Method::GET, &page_path, None)?;
            items.extend(page.items);
            match page.next_page_token.filter(|token| !token.is_empty()) {
                Some(token) => next = Some(token),
                None => return Ok(items),
            }
        }
    }

    fn call<B: Serialize, R: DeserializeOwned>(
        &self,
        operation: &'static str,
        method: Method,
        path: &str,
        body: Option<&B>,
    ) -> Result<R, ApiError> {
        let body = self.send(operation, method, path, body)?;
        serde_json::from_slice(&body).map_err(|error| ApiError::Decode {
            operation,
            reason: error.to_string(),
        })
    }

    fn send<B: Serialize>(
        &self,
        operation: &'static str,
        method: Method,
        path: &str,
        body: Option<&B>,
    ) -> Result<Vec<u8>, ApiError> {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.endpoint))
            .header("Accept", "application/json")
            .header(
                "User-Agent",
                concat!("carina-provider-sakura/", env!("CARGO_PKG_VERSION")),
            );
        let body = match body {
            Some(body) => {
                request = request.header("Content-Type", "application/json");
                serde_json::to_vec(body).map_err(|error| ApiError::Encode {
                    operation,
                    reason: error.to_string(),
                })?
            }
            None => Vec::new(),
        };
        let request = request.body(body).map_err(|error| ApiError::Encode {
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
fn path_segment(value: &str) -> String {
    percent_encode(value).replace('.', "%2E")
}

/// Percent-encode a value for use in a query string.
fn query_value(value: &str) -> String {
    percent_encode(value)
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
        assert_eq!(percent_encode("../x"), "..%2Fx");
        assert_eq!(path_segment(".."), "%2E%2E");
    }
}
