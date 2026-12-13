//! SAKURA Cloud Simple Notification (シンプル通知) API.
//!
//! The client and types are generated from
//! `openapi/simple-notification-api.yaml` (see `src/generated/`); this
//! module adds provider-side constants and the one request the spec cannot
//! express.

pub use crate::generated::simple_notification::{Client, DEFAULT_ENDPOINT, types};

use crate::openapi_runtime::{ApiError, Call};
use crate::transport::Transport;
use http::Method;
use types::ListCommonServiceItemsResponse;

/// The environment variable that overrides the endpoint.
///
/// It is the variable the SAKURA Cloud SDKs and `sakumock env` use, so a
/// sakumock dotenv works unchanged.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_SIMPLE_NOTIFICATION";

/// `GET /commonserviceitem?{"Filter":{"Provider.Class":"<class>"}}`.
///
/// `/commonserviceitem` lists every common service item of the account,
/// and the filter is a bare JSON query string that OpenAPI cannot
/// describe (the spec documents it only in the operation's description).
/// Prefer this to the generated `list_common_service_items`: without the
/// filter the response holds items of other services, which do not decode.
pub fn list_items<T: Transport + ?Sized>(
    transport: &T,
    endpoint: &str,
    class: &str,
) -> Result<ListCommonServiceItemsResponse, ApiError> {
    Call::new(
        transport,
        endpoint.trim_end_matches('/'),
        "listCommonServiceItems",
        Method::GET,
        format!("/commonserviceitem?{}", filter(class)),
    )
    .send_json()
}

/// The percent-encoded `{"Filter":{"Provider.Class":"<class>"}}` query.
fn filter(class: &str) -> String {
    format!("%7B%22Filter%22%3A%7B%22Provider.Class%22%3A%22{class}%22%7D%7D")
}

#[cfg(test)]
mod tests {
    #[test]
    fn filter_encodes_the_provider_class() {
        assert_eq!(
            super::filter("saknoticegroup"),
            "%7B%22Filter%22%3A%7B%22Provider.Class%22%3A%22saknoticegroup%22%7D%7D"
        );
    }
}
