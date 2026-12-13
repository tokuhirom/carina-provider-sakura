//! EvaluationRule and AutomatedAction provider lifecycles against sakumock.

mod support;

use carina_plugin_sdk::protocol::types::CreateStep as WireCreateStep;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CarinaProvider, UpdateOutcome, dispatch_create};
use carina_provider_sakura::SakuraProvider;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport};

fn provider(mock: &Sakumock) -> SakuraProvider<SignedTransport> {
    SakuraProvider::with_transport(SignedTransport::default())
        .with_security_control_endpoint(mock.endpoint())
}

fn resource_id(resource_type: &str, identity: &str) -> ResourceId {
    ResourceId {
        provider: "sakura".into(),
        resource_type: resource_type.into(),
        identity: identity.into(),
    }
}

fn create(
    provider: &SakuraProvider<SignedTransport>,
    id: &ResourceId,
    attributes: BTreeMap<String, Value>,
) -> (AppliedIdentifier, BTreeMap<String, Value>) {
    let step = dispatch_create(
        provider,
        id,
        CreateRequest {
            resource: Resource {
                id: id.clone(),
                attributes,
                directives: Default::default(),
            },
        },
    )
    .unwrap();
    let WireCreateStep::Success {
        identifier,
        attributes,
    } = step
    else {
        panic!("expected a successful create, got {step:?}");
    };
    (identifier, attributes)
}

fn read(
    provider: &SakuraProvider<SignedTransport>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Option<BTreeMap<String, Value>> {
    provider
        .read(id, identifier, ReadRequest)
        .unwrap()
        .into_found()
        .map(|state| state.attributes)
}

fn update(
    provider: &SakuraProvider<SignedTransport>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    from: &BTreeMap<String, Value>,
    ops: Vec<PatchOp>,
) -> Result<BTreeMap<String, PersistedValue>, ProviderError> {
    let outcome = provider.update(
        id,
        identifier,
        UpdateRequest {
            from: PersistedState {
                id: id.clone(),
                identifier: Some(identifier.as_str().into()),
                attributes: from
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone().into()))
                    .collect(),
                exists: true,
            },
            patch: UpdatePatch { ops },
        },
    )?;
    let UpdateOutcome::Done(carina_plugin_sdk::types::UpdateOutcome::Success { state }) = outcome
    else {
        panic!("expected a successful update");
    };
    Ok(state.attributes)
}

fn strings(values: &[&str]) -> Value {
    Value::StringList(values.iter().map(|value| value.to_string()).collect())
}

// -- sakura.security_control.EvaluationRule ----------------------------------

const EVALUATION_RULE: &str = "security_control.EvaluationRule";

#[test]
fn evaluation_rule_create_read_update_delete() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let provider = provider(&mock);
    let id = resource_id(EVALUATION_RULE, "server_no_public_ip");

    let (identifier, attributes) = create(
        &provider,
        &id,
        BTreeMap::from([
            (
                "evaluation_rule_id".into(),
                Value::String("server-no-public-ip".into()),
            ),
            ("service_principal_id".into(), Value::String("100".into())),
            ("zones".into(), strings(&["is1a", "tk1a"])),
        ]),
    );
    assert_eq!(identifier.as_str(), "server-no-public-ip");
    assert_eq!(attributes["is_enabled"], Value::Bool(true));
    assert_eq!(attributes["zones"], strings(&["is1a", "tk1a"]));
    assert_eq!(
        attributes["service_principal_id"],
        Value::String("100".into())
    );
    assert!(attributes.contains_key("iam_roles_required"));
    assert_eq!(read(&provider, &id, &identifier), Some(attributes.clone()));

    // Dropping the zone list evaluates every zone.
    let updated = update(
        &provider,
        &id,
        &identifier,
        &attributes,
        vec![
            PatchOp::Remove {
                key: "zones".into(),
            },
            PatchOp::Replace {
                key: "service_principal_id".into(),
                value: Value::String("200".into()),
            },
        ],
    )
    .unwrap();
    assert!(!updated.contains_key("zones"));
    assert_eq!(
        updated["service_principal_id"],
        PersistedValue::String("200".into())
    );

    // The rule ID is create-only.
    let error = update(
        &provider,
        &id,
        &identifier,
        &attributes,
        vec![PatchOp::Replace {
            key: "evaluation_rule_id".into(),
            value: Value::String("dba-no-public-ip".into()),
        }],
    );
    assert!(error.is_err());

    provider
        .delete(&id, &identifier, DeleteRequest::default())
        .unwrap();
    let after = read(&provider, &id, &identifier).expect("rules cannot be removed");
    assert_eq!(after["is_enabled"], Value::Bool(false));
    assert_eq!(after["service_principal_id"], Value::String("200".into()));
}

#[test]
fn evaluation_rule_without_parameters() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let provider = provider(&mock);
    let id = resource_id(EVALUATION_RULE, "threats");
    let (identifier, attributes) = create(
        &provider,
        &id,
        BTreeMap::from([(
            "evaluation_rule_id".into(),
            Value::String("addon-threat-detections".into()),
        )]),
    );
    assert_eq!(identifier.as_str(), "addon-threat-detections");
    assert_eq!(attributes["is_enabled"], Value::Bool(true));
    assert!(!attributes.contains_key("service_principal_id"));
}

#[test]
fn evaluation_rule_object_storage_sites() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let provider = provider(&mock);
    let id = resource_id(EVALUATION_RULE, "bucket_encryption");
    let (_, attributes) = create(
        &provider,
        &id,
        BTreeMap::from([
            (
                "evaluation_rule_id".into(),
                Value::String("objectstorage-bucket-encryption-enabled".into()),
            ),
            ("service_principal_id".into(), Value::String("100".into())),
            ("sites".into(), strings(&["isk01"])),
            ("is_enabled".into(), Value::Bool(false)),
        ]),
    );
    assert_eq!(attributes["sites"], strings(&["isk01"]));
    assert_eq!(attributes["is_enabled"], Value::Bool(false));
}

// -- sakura.security_control.AutomatedAction ---------------------------------

const AUTOMATED_ACTION: &str = "security_control.AutomatedAction";

fn notification() -> Value {
    Value::Map(BTreeMap::from([
        ("service_principal_id".into(), Value::String("100".into())),
        ("notification_group_id".into(), Value::String("200".into())),
    ]))
}

#[test]
fn automated_action_create_read_update_delete() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let provider = provider(&mock);
    let id = resource_id(AUTOMATED_ACTION, "notify");

    let (identifier, attributes) = create(
        &provider,
        &id,
        BTreeMap::from([
            ("name".into(), Value::String("notify".into())),
            (
                "description".into(),
                Value::String("Notify on findings".into()),
            ),
            ("execution_condition".into(), Value::String("true".into())),
            ("simple_notification".into(), notification()),
        ]),
    );
    assert_eq!(
        attributes["automated_action_id"],
        Value::String(identifier.as_str().into())
    );
    assert_eq!(attributes["is_enabled"], Value::Bool(true));
    assert_eq!(attributes["simple_notification"], notification());
    assert!(attributes.contains_key("created_at"));
    assert_eq!(read(&provider, &id, &identifier), Some(attributes.clone()));

    // Switch the action to a workflow run and disable it.
    let workflow = Value::Map(BTreeMap::from([
        ("service_principal_id".into(), Value::String("100".into())),
        ("workflow_id".into(), Value::String("300".into())),
        ("revision_id".into(), Value::Int(2)),
        (
            "args".into(),
            Value::Map(BTreeMap::from([
                ("server_id".into(), Value::Int(1)),
                ("dry_run".into(), Value::Bool(true)),
                (
                    "tags".into(),
                    Value::List(vec![
                        Value::String("web".into()),
                        Value::Float(1.5.try_into().unwrap()),
                    ]),
                ),
                (
                    "options".into(),
                    Value::Map(BTreeMap::from([(
                        "reason".into(),
                        Value::String("finding".into()),
                    )])),
                ),
            ])),
        ),
    ]));
    let updated = update(
        &provider,
        &id,
        &identifier,
        &attributes,
        vec![
            PatchOp::Remove {
                key: "simple_notification".into(),
            },
            PatchOp::Replace {
                key: "workflow".into(),
                value: workflow.clone(),
            },
            PatchOp::Replace {
                key: "is_enabled".into(),
                value: Value::Bool(false),
            },
        ],
    )
    .unwrap();
    assert_eq!(updated["workflow"], workflow.into());
    assert!(!updated.contains_key("simple_notification"));
    assert_eq!(updated["is_enabled"], PersistedValue::Bool(false));

    provider
        .delete(&id, &identifier, DeleteRequest::default())
        .unwrap();
    assert_eq!(read(&provider, &id, &identifier), None);
    // Deleting again is a no-op.
    provider
        .delete(&id, &identifier, DeleteRequest::default())
        .unwrap();
}

#[test]
fn automated_action_requires_exactly_one_action() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let provider = provider(&mock);
    let id = resource_id(AUTOMATED_ACTION, "broken");
    let verdict = dispatch_create(
        &provider,
        &id,
        CreateRequest {
            resource: Resource {
                id: id.clone(),
                attributes: BTreeMap::from([
                    ("name".into(), Value::String("broken".into())),
                    ("execution_condition".into(), Value::String("true".into())),
                ]),
                directives: Default::default(),
            },
        },
    )
    .unwrap_err();
    assert!(
        format!("{verdict:?}").starts_with("NotCreated(InvalidInput("),
        "{verdict:?}"
    );
}
