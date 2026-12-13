//! Wire types of the Security Control API.
//!
//! Field names and shapes follow `openapi/security-control-api.yaml`, the
//! portal spec as published. Only the fields the provider uses are modelled;
//! unknown response fields are ignored so additive API changes do not break
//! reads.

use serde::{Deserialize, Serialize};

/// `ActivationCreateInput`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivationCreateInput {
    pub service_principal_id: String,
}

/// `ActivationUpdateInput`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivationUpdateInput {
    pub service_principal_id: String,
    pub is_active: bool,
}

/// `ActivationOutput`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivationOutput {
    pub service_principal_id: String,
    pub is_active: bool,
    pub automated_action_limit: i64,
}

/// `ActionDefinition`: a union discriminated by `actionType`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "actionType", content = "actionParameter")]
pub enum ActionDefinition {
    #[serde(rename = "simpleNotification")]
    SimpleNotification(SimpleNotificationParameter),
    #[serde(rename = "workflows")]
    Workflows(WorkflowsParameter),
}

/// `SakuraSimpleNotification`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimpleNotificationParameter {
    pub service_principal_id: String,
    pub notification_group_id: String,
}

/// `SakuraWorkflows`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowsParameter {
    pub service_principal_id: String,
    pub workflow_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision_alias: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// `AutomatedActionInput`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomatedActionInput {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub action: ActionDefinition,
    pub execution_condition: String,
    pub is_enabled: bool,
}

/// `AutomatedActionOutput`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomatedActionOutput {
    pub automated_action_id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub action: ActionDefinition,
    pub execution_condition: String,
    pub is_enabled: bool,
    pub created_at: String,
}

/// One page of a list response.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    #[serde(default)]
    pub next_page_token: Option<String>,
}

/// `EvaluationRule`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationRule {
    pub rule: EvaluationRuleBody,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub iam_roles_required: Vec<String>,
    pub is_enabled: bool,
}

/// `EvaluationRuleInput`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationRuleInput {
    pub rule: EvaluationRuleBody,
    pub is_enabled: bool,
}

/// One member of `EvaluationRuleUnion`.
///
/// Every member carries `evaluationRuleId` and an optional `parameter`
/// whose shape depends on the rule. The parameter is modelled as the union
/// of the three parameter shapes the spec declares; [`EvaluationRuleId`]
/// says which fields a rule accepts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationRuleBody {
    pub evaluation_rule_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter: Option<EvaluationRuleParameter>,
}

/// The union of `EvaluationRuleParameters.EvaluationTarget`,
/// `ZonedEvaluationTarget` and `ObjectStorageEvaluationTarget`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationRuleParameter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_principal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zones: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sites: Option<Vec<String>>,
}

/// The parameter shape a rule accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterShape {
    /// The rule takes no parameter.
    None,
    /// `EvaluationTarget`: `servicePrincipalId` only.
    Target,
    /// `ZonedEvaluationTarget`: `servicePrincipalId` and `zones`.
    Zoned,
    /// `ObjectStorageEvaluationTarget`: `servicePrincipalId` and `sites`.
    ObjectStorage,
}

/// `EvaluationRuleID` with the parameter shape of each union member.
pub const EVALUATION_RULES: &[(&str, ParameterShape)] = &[
    ("server-no-public-ip", ParameterShape::Zoned),
    ("disk-encryption-enabled", ParameterShape::Zoned),
    ("dba-encryption-enabled", ParameterShape::Zoned),
    ("dba-no-public-ip", ParameterShape::Zoned),
    ("objectstorage-bucket-acl-changed", ParameterShape::Target),
    (
        "objectstorage-bucket-encryption-enabled",
        ParameterShape::ObjectStorage,
    ),
    ("addon-datalake-no-public-access", ParameterShape::Target),
    ("addon-dwh-no-public-access", ParameterShape::Target),
    ("addon-threat-detection-enabled", ParameterShape::Zoned),
    ("elb-logging-enabled", ParameterShape::Target),
    ("iam-member-operation-detected", ParameterShape::Target),
    ("nosql-encryption-enabled", ParameterShape::Zoned),
    ("addon-threat-detections", ParameterShape::None),
    ("addon-vulnerability-detections", ParameterShape::None),
];

/// Return the parameter shape of a known rule ID.
pub fn parameter_shape(rule_id: &str) -> Option<ParameterShape> {
    EVALUATION_RULES
        .iter()
        .find(|(id, _)| *id == rule_id)
        .map(|(_, shape)| *shape)
}

/// An RFC 7807 problem detail, as every error response of the API carries.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Problem {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
}
