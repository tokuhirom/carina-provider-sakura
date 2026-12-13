//! SAKURA Cloud Monitoring Suite API.
//!
//! The client and types are generated from
//! `openapi/monitoring-suite-api.yaml` (see `src/generated/`).

pub use crate::generated::monitoring_suite::{Client, DEFAULT_ENDPOINT, types};

/// The environment variable that overrides [`DEFAULT_ENDPOINT`], as in
/// sacloud-sdk-go (service key `monitoring_suite`) and `sakumock env`.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_MONITORING_SUITE";
