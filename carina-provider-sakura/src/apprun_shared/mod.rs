//! SAKURA Cloud AppRun (shared) API.
//!
//! The client and types are generated from `openapi/apprun-shared-api.yaml`
//! (see `src/generated/`).

pub use crate::generated::apprun_shared::{Client, DEFAULT_ENDPOINT, types};

/// The environment variable that overrides [`DEFAULT_ENDPOINT`], as in
/// sacloud-sdk-go and `sakumock env`.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_APPRUN_SHARED";
