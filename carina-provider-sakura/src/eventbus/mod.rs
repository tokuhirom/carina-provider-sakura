//! SAKURA Cloud EventBus API.
//!
//! The client and types are generated from `openapi/eventbus-api.yaml`
//! (see `src/generated/`); this module adds provider-side constants and the
//! requests the generated client cannot send as the provider needs them.

pub use crate::generated::eventbus::{Client, DEFAULT_ENDPOINT, types};

use crate::openapi_runtime::{ApiError, Call, path_segment};
use crate::transport::Transport;
use http::Method;
use types::{ListCommonServiceItemsResponse, UpdateCommonServiceItemResponse};

/// The environment variable that overrides the endpoint.
///
/// It is the variable the SAKURA Cloud SDKs and `sakumock env` use, so a
/// sakumock dotenv works unchanged.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_EVENTBUS";

/// `GET /commonserviceitem?{"Filter":{"Provider.Class":"<class>"}}`.
///
/// As for SimpleMQ and Simple Notification, `/commonserviceitem` lists
/// every common service item of the account and the class filter is a
/// bare JSON query string that OpenAPI cannot describe.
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
        format!(
            "/commonserviceitem?%7B%22Filter%22%3A%7B%22Provider.Class%22%3A%22{class}%22%7D%7D"
        ),
    )
    .send_json()
}

/// `PUT /commonserviceitem/{id}` with a body the caller has already
/// checked against `UpdateCommonServiceItemRequest`.
///
/// The generated request type skips an empty `Tags` list when it
/// serializes (`skip_serializing_if = "Vec::is_empty"`), so removing the
/// last tag would leave the tags unchanged. This sends `"Tags": []`.
pub fn update_item<T: Transport + ?Sized>(
    transport: &T,
    endpoint: &str,
    id: &str,
    body: &serde_json::Value,
) -> Result<UpdateCommonServiceItemResponse, ApiError> {
    let mut call = Call::new(
        transport,
        endpoint.trim_end_matches('/'),
        "updateCommonServiceItem",
        Method::PUT,
        format!("/commonserviceitem/{}", path_segment(id)),
    );
    call.json(body)?;
    call.send_json()
}
