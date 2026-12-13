//! SAKURA Cloud Secret Manager (シークレットマネージャ) API.
//!
//! The client and types are generated from `openapi/secretmanager-api.json`
//! (see `src/generated/`); this module adds provider-side constants.

pub use crate::generated::secretmanager::{Client, types};

/// The endpoint the provider uses.
///
/// As for KMS, the spec lists `is1a` first but sacloud-sdk-go and the
/// Terraform provider use `tk1a`; the provider follows the SDK.
pub const DEFAULT_ENDPOINT: &str = "https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1";

/// The environment variable that overrides the endpoint.
///
/// It is the variable the SAKURA Cloud SDKs and `sakumock env` use, so a
/// sakumock dotenv works unchanged.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_SECRETMANAGER";
