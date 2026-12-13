//! SAKURA Cloud KMS (鍵管理) API.
//!
//! The client and types are generated from `openapi/kms-api.json` (see
//! `src/generated/`); this module adds provider-side constants.

pub use crate::generated::kms::{Client, types};

/// The endpoint the provider uses.
///
/// The spec lists one server per zone with `is1a` first, while
/// sacloud-sdk-go and the Terraform provider use `tk1a`. The provider
/// follows the SDK so keys made with either tool are the same keys. See
/// docs/feedback/sakura-cloud/kms-secret-manager.md.
pub const DEFAULT_ENDPOINT: &str = "https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1";

/// The environment variable that overrides the endpoint.
///
/// It is the variable the SAKURA Cloud SDKs and `sakumock env` use, so a
/// sakumock dotenv works unchanged.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_KMS";
