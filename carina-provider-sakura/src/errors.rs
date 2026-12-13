//! Mapping API failures to Carina provider errors.

use crate::PROVIDER_NAME;
use crate::security_control::client::ApiError;
use crate::transport::TransportError;
use carina_plugin_sdk::core::provider_text::Retryability;
use carina_plugin_sdk::types::ProviderError;

/// Convert an API failure into a provider error for `resource_type`.
pub(crate) fn provider_error(resource_type: &str, error: &ApiError) -> ProviderError {
    let message = error.to_string();
    let base = match error {
        ApiError::Transport(TransportError::Unauthenticated(_)) => {
            ProviderError::invalid_input(message)
        }
        ApiError::Transport(_) => {
            ProviderError::api_error(message).with_retryability(Retryability::Transient)
        }
        ApiError::Status { status, .. } => match status.as_u16() {
            400 | 409 | 422 => ProviderError::invalid_input(message),
            404 => ProviderError::not_found(message),
            408 | 504 => ProviderError::timeout(message),
            429 | 502 | 503 => {
                ProviderError::api_error(message).with_retryability(Retryability::Transient)
            }
            _ => ProviderError::api_error(message),
        },
        ApiError::Encode { .. } => ProviderError::internal(message),
        ApiError::Decode { .. } => ProviderError::api_error(message),
    };
    let base = base.for_provider(PROVIDER_NAME);
    let base = match error.operation() {
        Some(operation) => base.with_operation(format!("{resource_type}.{operation}")),
        None => base,
    };
    match error.status() {
        Some(status) => base.with_status(status.as_u16()),
        None => base,
    }
}
