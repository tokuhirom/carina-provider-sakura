//! `sakura.security_control.AutomatedAction`.
//!
//! An automated action runs when a finding matches its CEL
//! `execution_condition`. The action is either a simple notification or a
//! workflow run; the schema exposes them as two mutually exclusive blocks.

use crate::SakuraProvider;
use crate::attrs::{Attrs, check_patch_keys, invalid, persisted, put_some};
use crate::errors::provider_error;
use crate::schema::AUTOMATED_ACTION;
use crate::security_control::Client;
use crate::security_control::types::{
    ActionDefinition, ActionDefinitionSimpleNotification,
    ActionDefinitionSimpleNotificationActionType, ActionDefinitionWorkflows,
    ActionDefinitionWorkflowsActionType, AutomatedActionId, AutomatedActionInput,
    AutomatedActionOutput, SakuraSimpleNotification, SakuraWorkflows,
};
use crate::transport::Transport;
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use std::collections::BTreeMap;

pub(crate) const SIMPLE_NOTIFICATION: &str = "simple_notification";
pub(crate) const WORKFLOW: &str = "workflow";

/// Every user-settable attribute; all of them update in place.
const UPDATABLE: [&str; 6] = [
    "name",
    "description",
    "execution_condition",
    "is_enabled",
    SIMPLE_NOTIFICATION,
    WORKFLOW,
];

/// Upper bound on list pages walked while recovering an uncertain create.
const MAX_RECOVERY_PAGES: usize = 20;

fn action(attrs: &Attrs) -> Result<ActionDefinition, ProviderError> {
    match (attrs.block(SIMPLE_NOTIFICATION)?, attrs.block(WORKFLOW)?) {
        (Some(notification), None) => Ok(ActionDefinition::SimpleNotification(
            ActionDefinitionSimpleNotification {
                action_type: ActionDefinitionSimpleNotificationActionType::SimpleNotification,
                action_parameter: SakuraSimpleNotification {
                    service_principal_id: notification.required_string("service_principal_id")?,
                    notification_group_id: notification.required_string("notification_group_id")?,
                },
            },
        )),
        (None, Some(workflow)) => Ok(ActionDefinition::Workflows(ActionDefinitionWorkflows {
            action_type: ActionDefinitionWorkflowsActionType::Workflows,
            action_parameter: SakuraWorkflows {
                service_principal_id: workflow.required_string("service_principal_id")?,
                workflow_id: workflow.required_string("workflow_id")?,
                args: workflow.object("args")?.map(encode_args),
                name: workflow.string("name")?,
                revision_alias: workflow.string("revision_alias")?,
                revision_id: workflow.int("revision_id")?,
            },
        })),
        _ => Err(invalid(format!(
            "exactly one of {SIMPLE_NOTIFICATION} or {WORKFLOW} must be set"
        ))),
    }
}

fn input(attrs: &Attrs) -> Result<AutomatedActionInput, ProviderError> {
    if attrs.contains(SIMPLE_NOTIFICATION) == attrs.contains(WORKFLOW) {
        return Err(invalid(format!(
            "exactly one of {SIMPLE_NOTIFICATION} or {WORKFLOW} must be set"
        )));
    }
    Ok(AutomatedActionInput {
        name: attrs.required_string("name")?,
        description: attrs.string("description")?,
        execution_condition: attrs.required_string("execution_condition")?,
        is_enabled: attrs.bool_or("is_enabled", true)?,
        action: action(attrs)?,
    })
}

/// Encode `workflow.args` as the JSON string the API expects.
fn encode_args(args: serde_json::Map<String, serde_json::Value>) -> String {
    serde_json::Value::Object(args).to_string()
}

/// Decode the API's `args` JSON string into a map.
///
/// The schema models `args` as a map, so only a JSON object can be
/// observed. Anything else (an action edited outside Carina) is reported
/// as absent, which shows up as drift against the declared map.
fn decode_args(args: &str) -> Option<Value> {
    match serde_json::from_str::<serde_json::Value>(args) {
        Ok(object @ serde_json::Value::Object(_)) => serde_json::from_value(object).ok(),
        _ => None,
    }
}

/// `action` with its workflow `args` parsed, so that two encodings of the
/// same JSON compare equal.
fn comparable(action: &ActionDefinition) -> (ActionDefinition, Option<serde_json::Value>) {
    match action {
        ActionDefinition::Workflows(workflow) => {
            let mut workflow = workflow.clone();
            let args =
                workflow.action_parameter.args.take().map(|args| {
                    serde_json::from_str(&args).unwrap_or(serde_json::Value::String(args))
                });
            (ActionDefinition::Workflows(workflow), args)
        }
        other => (other.clone(), None),
    }
}

/// Observed attributes of an automated action.
pub(crate) fn attributes(output: &AutomatedActionOutput) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::from([
        ("name".into(), Value::String(output.name.clone())),
        (
            "execution_condition".into(),
            Value::String(output.execution_condition.clone()),
        ),
        ("is_enabled".into(), Value::Bool(output.is_enabled)),
        (
            "automated_action_id".into(),
            Value::String(output.automated_action_id.0.clone()),
        ),
        (
            "created_at".into(),
            Value::String(output.created_at.to_rfc3339()),
        ),
    ]);
    put_some(
        &mut map,
        "description",
        output.description.clone().map(Value::String),
    );
    match &output.action {
        ActionDefinition::SimpleNotification(notification) => {
            let parameter = &notification.action_parameter;
            map.insert(
                SIMPLE_NOTIFICATION.into(),
                Value::Map(BTreeMap::from([
                    (
                        "service_principal_id".into(),
                        Value::String(parameter.service_principal_id.clone()),
                    ),
                    (
                        "notification_group_id".into(),
                        Value::String(parameter.notification_group_id.clone()),
                    ),
                ])),
            );
        }
        ActionDefinition::Workflows(workflow) => {
            let parameter = &workflow.action_parameter;
            let mut block = BTreeMap::from([
                (
                    "service_principal_id".into(),
                    Value::String(parameter.service_principal_id.clone()),
                ),
                (
                    "workflow_id".into(),
                    Value::String(parameter.workflow_id.clone()),
                ),
            ]);
            put_some(
                &mut block,
                "args",
                parameter.args.as_deref().and_then(decode_args),
            );
            put_some(
                &mut block,
                "name",
                parameter.name.clone().map(Value::String),
            );
            put_some(
                &mut block,
                "revision_alias",
                parameter.revision_alias.clone().map(Value::String),
            );
            put_some(
                &mut block,
                "revision_id",
                parameter.revision_id.map(Value::Int),
            );
            map.insert(WORKFLOW.into(), Value::Map(block));
        }
    }
    map
}

fn identifier_of(output: &AutomatedActionOutput) -> Result<AppliedIdentifier, ProviderError> {
    AppliedIdentifier::new(output.automated_action_id.0.clone())
        .map_err(|_| invalid("the API returned an empty automatedActionId"))
}

fn action_id(identifier: &AppliedIdentifier) -> AutomatedActionId {
    AutomatedActionId(identifier.as_str().to_string())
}

fn matches(output: &AutomatedActionOutput, input: &AutomatedActionInput) -> bool {
    output.name == input.name
        && output.description == input.description
        && output.execution_condition == input.execution_condition
        && output.is_enabled == input.is_enabled
        && comparable(&output.action) == comparable(&input.action)
}

/// Find the action an uncertain create may have made.
///
/// The API has no idempotency key, so the only evidence is an action whose
/// settings equal the request. `Ok(None)` means none (or more than one)
/// was found.
fn find_created<T: Transport>(
    client: &Client<'_, T>,
    input: &AutomatedActionInput,
) -> Result<Option<AutomatedActionOutput>, crate::openapi_runtime::ApiError> {
    let mut found = Vec::new();
    let mut next: Option<String> = None;
    for _ in 0..MAX_RECOVERY_PAGES {
        let page = client.list_automated_actions(Some(&100), next.as_ref(), None)?;
        found.extend(page.items.into_iter().filter(|item| matches(item, input)));
        next = page.next_page_token;
        if next.is_none() {
            break;
        }
    }
    Ok(match found.len() {
        1 => found.pop(),
        _ => None,
    })
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    match provider
        .security_control()
        .read_automated_action(&action_id(identifier))
    {
        Ok(output) => Ok(ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: attributes(&output),
            },
        }),
        Err(error) if error.is_not_found() => Ok(ReadOutcome::NotFound { id: id.clone() }),
        Err(error) => Err(provider_error(AUTOMATED_ACTION, &error)),
    }
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    _id: &ResourceId,
    request: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let input = match Attrs::desired(&request.resource.attributes).and_then(|attrs| input(&attrs)) {
        Ok(input) => input,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let client = provider.security_control();
    let output = match client.create_automated_action(&input) {
        Ok(output) => output,
        Err(error) if !error.outcome_unknown() => {
            return Err(attempt.not_created(provider_error(AUTOMATED_ACTION, &error)));
        }
        Err(error) => match find_created(&client, &input) {
            Ok(Some(output)) => output,
            // Without an identifier the only verdict available is
            // NotCreated. The message tells the operator to check for a
            // stray action. See docs/feedback/sakura-cloud/security-control.md.
            _ => {
                return Err(attempt.not_created(
                    ProviderError::api_error(format!(
                        "the create request may have reached SAKURA Cloud ({error}); check \
                         for an automated action named {:?} before retrying",
                        input.name
                    ))
                    .for_provider(crate::PROVIDER_NAME)
                    .with_operation(format!("{AUTOMATED_ACTION}.createAutomatedAction")),
                ));
            }
        },
    };
    let identifier = match identifier_of(&output) {
        Ok(identifier) => identifier,
        Err(error) => return Err(attempt.not_created(error)),
    };
    Ok(attempt
        .issued(identifier, Sent::AllRequestAttributes)
        .succeeded(attributes(&output)))
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    check_patch_keys(AUTOMATED_ACTION, &request, &UPDATABLE)?;
    let state = request.state_after_patch();
    let input = input(&Attrs::persisted(&state.attributes)?)?;
    let output = provider
        .security_control()
        .update_automated_action(&action_id(identifier), &input)
        .map_err(|error| provider_error(AUTOMATED_ACTION, &error))?;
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
    match provider
        .security_control()
        .delete_automated_action(&action_id(identifier))
    {
        Ok(()) => Ok(DeleteOutcome::Deleted),
        Err(error) if error.is_not_found() => Ok(DeleteOutcome::Deleted),
        Err(error) => Err(provider_error(AUTOMATED_ACTION, &error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("name".into(), Value::String("notify".into())),
            ("execution_condition".into(), Value::String("true".into())),
        ])
    }

    #[test]
    fn args_round_trip_through_the_json_string() {
        let args = Value::Map(BTreeMap::from([
            ("server_id".into(), Value::Int(12345)),
            ("names".into(), Value::List(vec![Value::String("a".into())])),
            (
                "nested".into(),
                Value::Map(BTreeMap::from([("on".into(), Value::Bool(true))])),
            ),
        ]));
        let mut attributes = base();
        attributes.insert(
            WORKFLOW.into(),
            Value::Map(BTreeMap::from([
                ("service_principal_id".into(), Value::String("1".into())),
                ("workflow_id".into(), Value::String("3".into())),
                ("args".into(), args.clone()),
            ])),
        );
        let input = input(&Attrs::desired(&attributes).unwrap()).unwrap();
        let ActionDefinition::Workflows(workflow) = &input.action else {
            panic!("expected a workflow action");
        };
        let encoded = workflow.action_parameter.args.clone().unwrap();
        assert_eq!(
            encoded,
            r#"{"names":["a"],"nested":{"on":true},"server_id":12345}"#
        );
        assert_eq!(decode_args(&encoded), Some(args.clone()));
        // The API may store the string with other spacing or key order.
        assert_eq!(
            decode_args(r#"{ "server_id": 12345, "nested": {"on": true}, "names": ["a"] }"#),
            Some(args)
        );
    }

    #[test]
    fn non_object_args_are_not_observed() {
        assert_eq!(decode_args(""), None);
        assert_eq!(decode_args("[1, 2]"), None);
        assert_eq!(decode_args("not json"), None);
        assert_eq!(decode_args("{}"), Some(Value::Map(BTreeMap::new())));
    }

    #[test]
    fn args_compare_by_json_value() {
        let workflow = |args: &str| {
            ActionDefinition::Workflows(ActionDefinitionWorkflows {
                action_type: ActionDefinitionWorkflowsActionType::Workflows,
                action_parameter: SakuraWorkflows {
                    service_principal_id: "1".into(),
                    workflow_id: "3".into(),
                    args: Some(args.into()),
                    name: None,
                    revision_alias: None,
                    revision_id: None,
                },
            })
        };
        assert_eq!(
            comparable(&workflow(r#"{"a":1,"b":2}"#)),
            comparable(&workflow(r#"{ "b": 2, "a": 1 }"#))
        );
        assert_ne!(
            comparable(&workflow(r#"{"a":1}"#)),
            comparable(&workflow(r#"{"a":2}"#))
        );
    }

    #[test]
    fn exactly_one_action_block_is_required() {
        let none = Attrs::desired(&base()).unwrap();
        assert!(input(&none).is_err());

        let mut both = base();
        let block = Value::Map(BTreeMap::from([
            ("service_principal_id".into(), Value::String("1".into())),
            ("notification_group_id".into(), Value::String("2".into())),
        ]));
        both.insert(SIMPLE_NOTIFICATION.into(), block.clone());
        both.insert(
            WORKFLOW.into(),
            Value::Map(BTreeMap::from([
                ("service_principal_id".into(), Value::String("1".into())),
                ("workflow_id".into(), Value::String("3".into())),
            ])),
        );
        assert!(input(&Attrs::desired(&both).unwrap()).is_err());

        let mut one = base();
        one.insert(SIMPLE_NOTIFICATION.into(), block);
        let input = input(&Attrs::desired(&one).unwrap()).unwrap();
        assert!(input.is_enabled, "is_enabled defaults to true");
        assert!(matches!(
            input.action,
            ActionDefinition::SimpleNotification(_)
        ));
    }
}
