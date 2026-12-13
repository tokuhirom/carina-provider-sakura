//! SAKURA Cloud SimpleMQ (シンプルMQ) queue API, the control plane that
//! creates and configures queues.
//!
//! The client and types are generated from `openapi/simple-mq-queue-api.yaml`
//! (see `src/generated/`); this module adds provider-side constants and the
//! one request the spec cannot express.

pub use crate::generated::simple_mq_queue::{Client, DEFAULT_ENDPOINT, types};

use crate::openapi_runtime::{ApiError, Call};
use crate::transport::Transport;
use http::Method;
use types::ListQueuesResponse;

/// The environment variable that overrides the endpoint.
///
/// It is the variable the SAKURA Cloud SDKs and `sakumock env` use, so a
/// sakumock dotenv works unchanged.
pub const ENDPOINT_ENV: &str = "SAKURA_ENDPOINTS_SIMPLE_MQ_QUEUE";

/// The raw query that limits `/commonserviceitem` to SimpleMQ queues.
///
/// `/commonserviceitem` lists every common service item of the account
/// (other services share the path), and the filter is a bare JSON query
/// string that OpenAPI cannot describe. sacloud-sdk-go patches its
/// generated client the same way (`api/simplemq/patch/01_list_filter.patch`).
const SIMPLEMQ_FILTER: &str = "%7B%22Filter%22%3A%7B%22Provider.Class%22%3A%22simplemq%22%7D%7D";

/// `GET /commonserviceitem?{"Filter":{"Provider.Class":"simplemq"}}`.
///
/// Prefer this to the generated `list_queues`: without the filter the
/// response can hold items of other services, which do not decode as
/// queues.
pub fn list_simple_mq_queues<T: Transport + ?Sized>(
    transport: &T,
    endpoint: &str,
) -> Result<ListQueuesResponse, ApiError> {
    Call::new(
        transport,
        endpoint.trim_end_matches('/'),
        "listQueues",
        Method::GET,
        format!("/commonserviceitem?{SIMPLEMQ_FILTER}"),
    )
    .send_json()
}

#[cfg(test)]
mod tests {
    #[test]
    fn filter_is_the_encoded_sdk_filter() {
        let decoded: String = {
            let bytes = super::SIMPLEMQ_FILTER.as_bytes();
            let mut out = Vec::new();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'%' {
                    let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap();
                    out.push(u8::from_str_radix(hex, 16).unwrap());
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            String::from_utf8(out).unwrap()
        };
        assert_eq!(decoded, r#"{"Filter":{"Provider.Class":"simplemq"}}"#);
    }
}
