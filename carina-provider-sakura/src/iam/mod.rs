//! SAKURA Cloud IAM API.
//!
//! The client and types are generated from `openapi/iam-api.yaml` (see
//! `src/generated/`); this module adds provider-side constants. The token
//! exchange (`POST /service-principals/oauth2/token`) is not generated:
//! the Go wrapper `cmd/carina-sakura` performs it (ADR 0008).

pub use crate::generated::iam::{Client, DEFAULT_ENDPOINT, types};

/// The environment variable that overrides the endpoint.
///
/// It is the variable the SAKURA Cloud SDKs and `sakumock env` use, so a
/// sakumock dotenv works unchanged.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_IAM";
