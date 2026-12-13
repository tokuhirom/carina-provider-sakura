//! SAKURA Cloud Networking Suite API.
//!
//! The client and types are generated from
//! `openapi/networking-suite-api.yaml` (see `src/generated/`).

pub use crate::generated::networking_suite::{Client, DEFAULT_ENDPOINT, types};

/// The environment variable that overrides [`DEFAULT_ENDPOINT`], as in
/// sacloud-sdk-go (service key `networking_suite`) and `sakumock env`.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_NETWORKING_SUITE";
