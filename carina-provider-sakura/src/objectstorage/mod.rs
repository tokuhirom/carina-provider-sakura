//! SAKURA Cloud Object Storage API.
//!
//! The client and types are generated from `openapi/objectstorage-api.yaml`
//! (see `src/generated/`). The API has two bases under one root: the
//! federation API (`<root>/fed/v1`: buckets, replication) and one site API
//! per site (`<root>/<site>/v2`: the site account, bucket encryption,
//! permissions, bucket lists). The spec states this per operation with
//! `servers`, which the generator does not read, so the provider builds
//! the base URL itself ([`fed_endpoint`], [`site_endpoint`]).

pub use crate::generated::objectstorage::{Client, types};

/// The API root shared by the federation and site APIs.
pub const DEFAULT_ENDPOINT: &str =
    "https://secure.sakura.ad.jp/cloud/zone/is1a/api/objectstorage/1.0";

/// The environment variable that overrides the API root.
///
/// It is the variable sacloud-sdk-go and `sakumock env` use; like them,
/// the provider appends `fed/v1` or `<site>/v2`.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_OBJECT_STORAGE";

/// The federation API base under `root`.
pub(crate) fn fed_endpoint(root: &str) -> String {
    format!("{}/fed/v1", root.trim_end_matches('/'))
}

/// The site API base of `site` under `root`. `site` must be a valid site
/// ID ([`valid_site_id`]).
pub(crate) fn site_endpoint(root: &str, site: &str) -> String {
    format!("{}/{site}/v2", root.trim_end_matches('/'))
}

/// Site IDs are short lowercase names such as `isk01`.
pub(crate) fn valid_site_id(site: &str) -> bool {
    !site.is_empty()
        && site.len() <= 32
        && site
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}
