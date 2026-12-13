//! SAKURA Cloud CloudHSM API.
//!
//! The client and types are generated from `openapi/cloudhsm-api.json`
//! (see `src/generated/`); this module adds provider-side constants.

pub use crate::generated::cloudhsm::{Client, types};

/// The endpoint the provider uses.
///
/// The spec's first server is `is1a`, while sacloud-sdk-go and the
/// Terraform provider use `is1b`. The provider follows the SDK. See
/// docs/feedback/sakura-cloud/cloudhsm.md.
pub const DEFAULT_ENDPOINT: &str = "https://secure.sakura.ad.jp/cloud/zone/is1b/api/cloud/1.1";

/// The environment variable that overrides the endpoint, as in
/// sacloud-sdk-go (service key `cloudhsm`) and `sakumock env`.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_CLOUDHSM";
