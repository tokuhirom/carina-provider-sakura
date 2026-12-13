//! `sakura.security_control.EvaluationRule`.
//!
//! SAKURA Cloud defines a fixed set of evaluation rules per project. They
//! cannot be created or removed, only configured with `PUT
//! /evaluation_rules/{id}`. A Carina resource therefore manages the
//! configuration of one rule: create writes the desired configuration,
//! and delete disables the rule (`isEnabled: false`) while keeping its
//! parameters.

use crate::SakuraProvider;
use crate::attrs::{Attrs, check_patch_keys, invalid, persisted, put_some};
use crate::errors::provider_error;
use crate::schema::EVALUATION_RULE;
use crate::security_control::types::{
    EvaluationRule, EvaluationRuleId, EvaluationRuleInput, EvaluationRuleUnion,
};
use crate::transport::Transport;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;

/// Every evaluation rule ID the API defines, in spec order.
pub(crate) const RULE_IDS: [&str; 14] = [
    "server-no-public-ip",
    "disk-encryption-enabled",
    "dba-encryption-enabled",
    "dba-no-public-ip",
    "objectstorage-bucket-acl-changed",
    "objectstorage-bucket-encryption-enabled",
    "addon-datalake-no-public-access",
    "addon-dwh-no-public-access",
    "addon-threat-detection-enabled",
    "elb-logging-enabled",
    "iam-member-operation-detected",
    "nosql-encryption-enabled",
    "addon-threat-detections",
    "addon-vulnerability-detections",
];

/// Attributes that can change without replacing the resource.
const UPDATABLE: [&str; 4] = ["is_enabled", "service_principal_id", "zones", "sites"];

/// The parameter shape a rule accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ParameterKind {
    /// No parameters at all.
    None,
    /// `servicePrincipalId` only.
    Target,
    /// `servicePrincipalId` and `zones`.
    Zoned,
    /// `servicePrincipalId` and object storage `sites`.
    ObjectStorage,
}

pub(crate) fn parameter_kind(rule: EvaluationRuleId) -> ParameterKind {
    use EvaluationRuleId as Id;
    match rule {
        Id::ServerNoPublicIp
        | Id::DiskEncryptionEnabled
        | Id::DbaEncryptionEnabled
        | Id::DbaNoPublicIp
        | Id::AddonThreatDetectionEnabled
        | Id::NosqlEncryptionEnabled => ParameterKind::Zoned,
        Id::ObjectstorageBucketEncryptionEnabled => ParameterKind::ObjectStorage,
        Id::ObjectstorageBucketAclChanged
        | Id::AddonDatalakeNoPublicAccess
        | Id::AddonDwhNoPublicAccess
        | Id::ElbLoggingEnabled
        | Id::IamMemberOperationDetected => ParameterKind::Target,
        Id::AddonThreatDetections | Id::AddonVulnerabilityDetections => ParameterKind::None,
    }
}

fn parse_rule_id(value: &str) -> Result<EvaluationRuleId, ProviderError> {
    value.parse().map_err(|_| {
        invalid(format!(
            "unknown evaluation rule {value:?}; expected one of {}",
            RULE_IDS.join(", ")
        ))
    })
}

fn identifier_for(rule: EvaluationRuleId) -> AppliedIdentifier {
    AppliedIdentifier::new(rule.to_string()).expect("rule IDs are non-empty")
}

fn rule_from_identifier(identifier: &AppliedIdentifier) -> Result<EvaluationRuleId, ProviderError> {
    parse_rule_id(identifier.as_str())
}

/// The desired configuration of one rule.
#[derive(Debug)]
struct Desired {
    rule: EvaluationRuleId,
    is_enabled: bool,
    service_principal_id: Option<String>,
    zones: Option<Vec<String>>,
    sites: Option<Vec<String>>,
}

impl Desired {
    fn from_attrs(attrs: &Attrs) -> Result<Self, ProviderError> {
        let rule = parse_rule_id(&attrs.required_string("evaluation_rule_id")?)?;
        let desired = Self {
            rule,
            is_enabled: attrs.bool_or("is_enabled", true)?,
            service_principal_id: attrs.string("service_principal_id")?,
            zones: attrs.string_list("zones")?,
            sites: attrs.string_list("sites")?,
        };
        let kind = parameter_kind(rule);
        if desired.service_principal_id.is_some() && kind == ParameterKind::None {
            return Err(invalid(format!(
                "evaluation rule {rule} does not take service_principal_id"
            )));
        }
        if desired.zones.is_some() && kind != ParameterKind::Zoned {
            return Err(invalid(format!(
                "evaluation rule {rule} does not take zones"
            )));
        }
        if desired.sites.is_some() && kind != ParameterKind::ObjectStorage {
            return Err(invalid(format!(
                "evaluation rule {rule} does not take sites"
            )));
        }
        Ok(desired)
    }

    fn input(&self) -> Result<EvaluationRuleInput, ProviderError> {
        let mut parameter = Map::new();
        if let Some(id) = &self.service_principal_id {
            parameter.insert("servicePrincipalId".into(), json!(id));
        }
        if let Some(zones) = &self.zones {
            parameter.insert("zones".into(), json!(zones));
        }
        if let Some(sites) = &self.sites {
            parameter.insert("sites".into(), json!(sites));
        }
        let mut rule = Map::new();
        rule.insert("evaluationRuleId".into(), json!(self.rule.to_string()));
        if !parameter.is_empty() {
            rule.insert("parameter".into(), Json::Object(parameter));
        }
        // The union is untagged and each member pins its own rule ID, so
        // decoding picks exactly the member for `self.rule`.
        let rule: EvaluationRuleUnion = serde_json::from_value(Json::Object(rule))
            .map_err(|error| invalid(format!("invalid parameters for {}: {error}", self.rule)))?;
        Ok(EvaluationRuleInput {
            rule,
            is_enabled: self.is_enabled,
        })
    }
}

/// Observed attributes of a rule.
pub(crate) fn attributes(rule: &EvaluationRule) -> BTreeMap<String, Value> {
    let union = serde_json::to_value(&rule.rule).unwrap_or(Json::Null);
    let rule_id = union
        .get("evaluationRuleId")
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_string();
    let parameter = union.get("parameter");
    let string_list = |key: &str| {
        parameter
            .and_then(|parameter| parameter.get(key))
            .and_then(Json::as_array)
            .filter(|items| !items.is_empty())
            .map(|items| {
                Value::StringList(
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect(),
                )
            })
    };

    let mut map = BTreeMap::from([
        ("evaluation_rule_id".into(), Value::String(rule_id)),
        ("is_enabled".into(), Value::Bool(rule.is_enabled)),
        (
            "iam_roles_required".into(),
            Value::StringList(rule.iam_roles_required.clone()),
        ),
    ]);
    put_some(
        &mut map,
        "description",
        rule.description.clone().map(Value::String),
    );
    put_some(
        &mut map,
        "service_principal_id",
        parameter
            .and_then(|parameter| parameter.get("servicePrincipalId"))
            .and_then(Json::as_str)
            .map(|id| Value::String(id.into())),
    );
    // An empty list means "every zone/site"; the API reports it the same
    // way as an omitted list, so only non-empty lists are observed.
    put_some(&mut map, "zones", string_list("zones"));
    put_some(&mut map, "sites", string_list("sites"));
    map
}

fn observe<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Observation<ReadOutcome, ProviderError> {
    match read(provider, id, identifier) {
        Ok(outcome) => Observation::Read(outcome),
        Err(error) => Observation::ReadFailed(error),
    }
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    let rule = rule_from_identifier(identifier)?;
    match provider.security_control().read_evaluation_rule(&rule) {
        Ok(output) => Ok(ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: attributes(&output),
            },
        }),
        Err(error) if error.is_not_found() => Ok(ReadOutcome::NotFound { id: id.clone() }),
        Err(error) => Err(provider_error(EVALUATION_RULE, &error)),
    }
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    request: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let input = match Attrs::desired(&request.resource.attributes)
        .and_then(|attrs| Desired::from_attrs(&attrs))
        .and_then(|desired| desired.input().map(|input| (desired.rule, input)))
    {
        Ok(input) => input,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let (rule, input) = input;
    match provider
        .security_control()
        .update_evaluation_rule(&rule, &input)
    {
        Ok(output) => Ok(attempt
            .issued(identifier_for(rule), Sent::AllRequestAttributes)
            .succeeded(attributes(&output))),
        Err(error) if !error.outcome_unknown() => {
            Err(attempt.not_created(provider_error(EVALUATION_RULE, &error)))
        }
        Err(error) => {
            // The rule always exists, so its identifier is known even when
            // the PUT's outcome is not. Let a read report what it holds.
            let issued = attempt.issued(identifier_for(rule), Sent::AllRequestAttributes);
            let observation = observe(provider, id, issued.identifier());
            Err(issued.identifier_reported(observation, provider_error(EVALUATION_RULE, &error)))
        }
    }
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    let rule = rule_from_identifier(identifier)?;
    check_patch_keys(EVALUATION_RULE, &request, &UPDATABLE)?;
    let state = request.state_after_patch();
    let desired = Desired::from_attrs(&Attrs::persisted(&state.attributes)?)?;
    if desired.rule != rule {
        return Err(invalid(format!(
            "evaluation_rule_id {} does not match the managed rule {rule}",
            desired.rule
        )));
    }
    let output = provider
        .security_control()
        .update_evaluation_rule(&rule, &desired.input()?)
        .map_err(|error| provider_error(EVALUATION_RULE, &error))?;
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: persisted(attributes(&output)),
            },
        },
    ))
}

pub(crate) fn delete<T: Transport>(
    provider: &SakuraProvider<T>,
    _id: &ResourceId,
    identifier: &AppliedIdentifier,
    _request: DeleteRequest,
) -> Result<DeleteOutcome<Never>, ProviderError> {
    let rule = rule_from_identifier(identifier)?;
    let client = provider.security_control();
    let current = match client.read_evaluation_rule(&rule) {
        Ok(current) => current,
        Err(error) if error.is_not_found() => return Ok(DeleteOutcome::Deleted),
        Err(error) => return Err(provider_error(EVALUATION_RULE, &error)),
    };
    if current.is_enabled {
        client
            .update_evaluation_rule(
                &rule,
                &EvaluationRuleInput {
                    rule: current.rule,
                    is_enabled: false,
                },
            )
            .map_err(|error| provider_error(EVALUATION_RULE, &error))?;
    }
    Ok(DeleteOutcome::Deleted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_id_parses_and_round_trips() {
        for value in RULE_IDS {
            let rule = parse_rule_id(value).unwrap();
            assert_eq!(rule.to_string(), value);
        }
        assert!(parse_rule_id("nope").is_err());
    }

    #[test]
    fn input_picks_the_member_of_the_rule() {
        for value in RULE_IDS {
            let rule = parse_rule_id(value).unwrap();
            let kind = parameter_kind(rule);
            let desired = Desired {
                rule,
                is_enabled: true,
                service_principal_id: (kind != ParameterKind::None).then(|| "100".into()),
                zones: (kind == ParameterKind::Zoned).then(|| vec!["is1a".into()]),
                sites: (kind == ParameterKind::ObjectStorage).then(|| vec!["isk01".into()]),
            };
            let input = desired.input().unwrap();
            let encoded = serde_json::to_value(&input.rule).unwrap();
            assert_eq!(encoded["evaluationRuleId"], value);
            if kind == ParameterKind::None {
                assert!(encoded.get("parameter").is_none());
            } else {
                assert_eq!(encoded["parameter"]["servicePrincipalId"], "100");
            }
        }
    }

    #[test]
    fn zones_are_rejected_for_rules_without_zones() {
        let attrs = Attrs::desired(&BTreeMap::from([
            (
                "evaluation_rule_id".into(),
                Value::String("elb-logging-enabled".into()),
            ),
            ("zones".into(), Value::StringList(vec!["is1a".into()])),
        ]))
        .unwrap();
        assert!(Desired::from_attrs(&attrs).is_err());
    }
}
