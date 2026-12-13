//! SAKURA Cloud Add-on API.
//!
//! The client and types are generated from `openapi/addon-api.yaml`
//! (see `src/generated/`); this module adds provider-side constants.

pub use crate::generated::addon::{Client, types};

/// The endpoint the provider uses: the spec's only server.
pub const DEFAULT_ENDPOINT: &str = "https://secure.sakura.ad.jp/cloud/api/addon/1.0";

/// The environment variable that overrides the endpoint, as in
/// sacloud-sdk-go (service key `addon`) and `sakumock env`.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_ADDON";
