//! SAKURA Cloud Security Control (セキュリティコントロール) API.
//!
//! The client and types are generated from `openapi/security-control-api.yaml`
//! (see `src/generated/`); this module adds provider-side constants.

pub use crate::generated::security_control::{Client, DEFAULT_ENDPOINT, types};

/// The environment variable that overrides the endpoint.
///
/// It is the variable the SAKURA Cloud SDKs and `sakumock env` use, so a
/// sakumock dotenv works unchanged.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_SECURITY_CONTROL";
