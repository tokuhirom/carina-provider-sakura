//! Security Control against sakumock: the API client and the provider's
//! resource lifecycle.

mod support;

use carina_plugin_sdk::protocol::types::CreateStep as WireCreateStep;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CarinaProvider, UpdateOutcome, dispatch_create};
use carina_provider_sakura::SakuraProvider;
use carina_provider_sakura::security_control::client::SecurityControlClient;
use carina_provider_sakura::security_control::model::*;
use std::collections::BTreeMap;
use support::{Sakumock, SignedTransport};

fn provider(mock: &Sakumock) -> SakuraProvider<SignedTransport> {
    SakuraProvider::with_transport(SignedTransport::default())
        .with_security_control_endpoint(mock.endpoint())
}

// -- API client --------------------------------------------------------------

#[test]
fn client_activation_lifecycle() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let transport = SignedTransport::default();
    let endpoint = mock.endpoint();
    let client = SecurityControlClient::new(&transport, &endpoint);

    assert!(client.read_activation().unwrap_err().is_not_found());

    let created = client
        .create_activation(&ActivationCreateInput {
            service_principal_id: "100".into(),
        })
        .unwrap();
    assert_eq!(created.service_principal_id, "100");
    assert!(created.is_active);
    assert!(created.automated_action_limit > 0);

    let conflict = client
        .create_activation(&ActivationCreateInput {
            service_principal_id: "100".into(),
        })
        .unwrap_err();
    assert_eq!(conflict.status().map(|s| s.as_u16()), Some(409));
    assert!(!conflict.outcome_unknown());

    let updated = client
        .update_activation(&ActivationUpdateInput {
            service_principal_id: "200".into(),
            is_active: false,
        })
        .unwrap();
    assert_eq!(updated.service_principal_id, "200");
    assert!(!updated.is_active);
    assert_eq!(client.read_activation().unwrap(), updated);
}

#[test]
fn client_evaluation_rules() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let transport = SignedTransport::default();
    let endpoint = mock.endpoint();
    let client = SecurityControlClient::new(&transport, &endpoint);

    let rules = client.list_evaluation_rules().unwrap();
    let ids: Vec<&str> = rules
        .iter()
        .map(|rule| rule.rule.evaluation_rule_id.as_str())
        .collect();
    let expected: Vec<&str> = EVALUATION_RULES.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, expected, "the model's rule table must match the spec");

    let updated = client
        .update_evaluation_rule(&EvaluationRuleInput {
            rule: EvaluationRuleBody {
                evaluation_rule_id: "server-no-public-ip".into(),
                parameter: Some(EvaluationRuleParameter {
                    service_principal_id: Some("100".into()),
                    zones: Some(vec!["is1a".into(), "tk1a".into()]),
                    sites: None,
                }),
            },
            is_enabled: true,
        })
        .unwrap();
    assert!(updated.is_enabled);
    assert_eq!(
        client.read_evaluation_rule("server-no-public-ip").unwrap(),
        updated
    );

    let unknown = client.read_evaluation_rule("no-such-rule").unwrap_err();
    assert!(unknown.is_not_found());
}

#[test]
fn client_automated_action_lifecycle() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let transport = SignedTransport::default();
    let endpoint = mock.endpoint();
    let client = SecurityControlClient::new(&transport, &endpoint);

    let input = AutomatedActionInput {
        name: "notify".into(),
        description: Some("Notify on findings".into()),
        action: ActionDefinition::SimpleNotification(SimpleNotificationParameter {
            service_principal_id: "100".into(),
            notification_group_id: "200".into(),
        }),
        execution_condition: "true".into(),
        is_enabled: true,
    };
    let created = client.create_automated_action(&input).unwrap();
    assert!(!created.automated_action_id.is_empty());
    assert_eq!(created.action, input.action);

    let workflows = AutomatedActionInput {
        name: "remediate".into(),
        description: None,
        action: ActionDefinition::Workflows(WorkflowsParameter {
            service_principal_id: "100".into(),
            workflow_id: "300".into(),
            revision_id: Some(2),
            revision_alias: None,
            args: Some(r#"{"server_id": 1}"#.into()),
            name: None,
        }),
        execution_condition: "true".into(),
        is_enabled: false,
    };
    let updated = client
        .update_automated_action(&created.automated_action_id, &workflows)
        .unwrap();
    assert_eq!(updated.automated_action_id, created.automated_action_id);
    assert_eq!(updated.action, workflows.action);
    assert!(!updated.is_enabled);

    let listed = client.list_automated_actions().unwrap();
    assert_eq!(listed, vec![updated]);

    client
        .delete_automated_action(&created.automated_action_id)
        .unwrap();
    assert!(
        client
            .read_automated_action(&created.automated_action_id)
            .unwrap_err()
            .is_not_found()
    );
}

// -- Provider: sakura.security_control.Activation ---------------------------

fn activation_id() -> ResourceId {
    ResourceId {
        provider: "sakura".into(),
        resource_type: "security_control.Activation".into(),
        identity: "activation".into(),
    }
}

fn activation_identifier() -> AppliedIdentifier {
    AppliedIdentifier::new("activation").unwrap()
}

fn activation_request(attributes: BTreeMap<String, Value>) -> CreateRequest {
    CreateRequest {
        resource: Resource {
            id: activation_id(),
            attributes,
            directives: Default::default(),
        },
    }
}

fn read_activation(provider: &SakuraProvider<SignedTransport>) -> Option<BTreeMap<String, Value>> {
    provider
        .read(&activation_id(), &activation_identifier(), ReadRequest)
        .unwrap()
        .into_found()
        .map(|state| state.attributes)
}

#[test]
fn activation_create_read_update_delete() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let provider = provider(&mock);

    assert_eq!(read_activation(&provider), None);

    let step = dispatch_create(
        &provider,
        &activation_id(),
        activation_request(BTreeMap::from([(
            "service_principal_id".into(),
            Value::String("100".into()),
        )])),
    )
    .unwrap();
    let WireCreateStep::Success {
        identifier,
        attributes,
    } = step
    else {
        panic!("expected a successful create, got {step:?}");
    };
    assert_eq!(identifier.as_str(), "activation");
    assert_eq!(
        attributes["service_principal_id"],
        Value::String("100".into())
    );
    assert_eq!(attributes["is_active"], Value::Bool(true));
    assert!(matches!(attributes["automated_action_limit"], Value::Int(limit) if limit > 0));
    assert_eq!(read_activation(&provider), Some(attributes.clone()));

    let outcome = provider
        .update(
            &activation_id(),
            &activation_identifier(),
            UpdateRequest {
                from: PersistedState {
                    id: activation_id(),
                    identifier: Some("activation".into()),
                    attributes: attributes
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone().into()))
                        .collect(),
                    exists: true,
                },
                patch: UpdatePatch {
                    ops: vec![PatchOp::Replace {
                        key: "service_principal_id".into(),
                        value: Value::String("200".into()),
                    }],
                },
            },
        )
        .unwrap();
    let UpdateOutcome::Done(carina_plugin_sdk::types::UpdateOutcome::Success { state }) = outcome
    else {
        panic!("expected a successful update");
    };
    assert_eq!(
        state.attributes["service_principal_id"],
        PersistedValue::String("200".into())
    );

    provider
        .delete(
            &activation_id(),
            &activation_identifier(),
            DeleteRequest::default(),
        )
        .unwrap();
    let after = read_activation(&provider).expect("the activation cannot be removed");
    assert_eq!(after["is_active"], Value::Bool(false));
    assert_eq!(after["service_principal_id"], Value::String("200".into()));
}

#[test]
fn activation_create_inactive_issues_follow_up_update() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let provider = provider(&mock);

    let step = dispatch_create(
        &provider,
        &activation_id(),
        activation_request(BTreeMap::from([
            ("service_principal_id".into(), Value::String("100".into())),
            ("is_active".into(), Value::Bool(false)),
        ])),
    )
    .unwrap();
    let WireCreateStep::Success { attributes, .. } = step else {
        panic!("expected a successful create, got {step:?}");
    };
    assert_eq!(attributes["is_active"], Value::Bool(false));
    assert_eq!(
        read_activation(&provider).unwrap()["is_active"],
        Value::Bool(false)
    );
}

#[test]
fn activation_create_conflict_is_not_created() {
    let Some(mock) = Sakumock::start() else {
        return;
    };
    let provider = provider(&mock);
    let request = || {
        activation_request(BTreeMap::from([(
            "service_principal_id".into(),
            Value::String("100".into()),
        )]))
    };
    dispatch_create(&provider, &activation_id(), request()).unwrap();
    let verdict = dispatch_create(&provider, &activation_id(), request()).unwrap_err();
    // A 409 proves the request was rejected, so nothing was created. The
    // message itself is opaque provider text until the host binds it.
    let rendered = format!("{verdict:?}");
    assert!(
        rendered.starts_with("NotCreated(InvalidInput("),
        "{rendered}"
    );
}
