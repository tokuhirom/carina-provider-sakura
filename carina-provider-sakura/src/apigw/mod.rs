//! SAKURA Cloud API Gateway API.
//!
//! The client and types are generated from `openapi/apigw-api.yaml` (see
//! `src/generated/`).

pub use crate::generated::apigw::{Client, DEFAULT_ENDPOINT, types};

/// The environment variable that overrides [`DEFAULT_ENDPOINT`], as in
/// sacloud-sdk-go and `sakumock env`.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_APIGW";
