//! Resource schemas.

use carina_plugin_sdk::core::provider_text::ProviderDiagnostic;
use carina_plugin_sdk::core::resource::{ConcreteValue, Value};
use carina_plugin_sdk::core::schema::{
    AttributeSchema, AttributeType, ResourceSchema, ValidatedResourceSchema,
};
use carina_plugin_sdk::expect_diagnostic;

/// `sakura.security_control.Activation`.
pub(crate) const ACTIVATION: &str = "security_control.Activation";

pub(crate) fn activation() -> ValidatedResourceSchema {
    expect_diagnostic(
        ResourceSchema::new(ACTIVATION)
            .with_description(
                "Security Control activation of the current project. The project has at most \
                 one activation; deleting it turns Security Control off, because the API has no \
                 way to remove an activation.",
            )
            .attribute(
                AttributeSchema::required("service_principal_id", AttributeType::string())
                    .with_description(
                        "ID of the service principal that grants Security Control read access \
                         to the evaluated resources",
                    )
                    .build(),
            )
            .attribute(
                AttributeSchema::optional("is_active", AttributeType::bool())
                    .with_description("Whether Security Control is enabled for the project")
                    .with_default(Value::Concrete(ConcreteValue::Bool(true)))
                    .build(),
            )
            .attribute(
                AttributeSchema::provider_populated("automated_action_limit", AttributeType::int())
                    .with_description(
                        "Maximum number of automated actions the project can register",
                    )
                    .build(),
            )
            .default_prevent_destroy()
            .validate()
            .map_err(ProviderDiagnostic::new),
    )
}
