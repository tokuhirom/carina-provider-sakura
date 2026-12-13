//! `sakura.security_control.Activation`.
//!
//! The activation is a per-project singleton: `POST /activation` creates it
//! once, `PUT /activation` changes it, and nothing removes it. Delete
//! therefore turns Security Control off (`isActive: false`).

use crate::errors::provider_error;
use crate::schema::ACTIVATION;
use crate::security_control::types::{
    ActivationCreateInput, ActivationOutput, ActivationUpdateInput,
};
use crate::transport::Transport;
use crate::{PROVIDER_NAME, SakuraProvider};
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Sent};
use std::collections::BTreeMap;

/// The applied identifier of the project's activation.
///
/// The API is scoped to the project the credentials belong to, so there is
/// no server-assigned ID. A fixed identifier keeps state rows stable.
pub(crate) const IDENTIFIER: &str = "activation";

fn invalid(message: impl Into<String>) -> ProviderError {
    ProviderError::invalid_input(message.into()).for_provider(PROVIDER_NAME)
}

fn identifier() -> AppliedIdentifier {
    AppliedIdentifier::new(IDENTIFIER).expect("the activation identifier is non-empty")
}

fn attributes(output: &ActivationOutput) -> BTreeMap<String, Value> {
    BTreeMap::from([
        (
            "service_principal_id".into(),
            Value::String(output.service_principal_id.clone()),
        ),
        ("is_active".into(), Value::Bool(output.is_active)),
        (
            "automated_action_limit".into(),
            Value::Int(output.automated_action_limit),
        ),
    ])
}

/// The desired inputs of an activation.
struct Desired {
    service_principal_id: String,
    is_active: bool,
}

fn desired(attributes: &BTreeMap<String, Value>) -> Result<Desired, ProviderError> {
    let service_principal_id = match attributes.get("service_principal_id") {
        Some(Value::String(id)) if !id.is_empty() => id.clone(),
        _ => {
            return Err(invalid(
                "service_principal_id is required and must be a non-empty string",
            ));
        }
    };
    let is_active = match attributes.get("is_active") {
        None => true,
        Some(Value::Bool(value)) => *value,
        Some(_) => return Err(invalid("is_active must be a boolean")),
    };
    Ok(Desired {
        service_principal_id,
        is_active,
    })
}

fn persisted_desired(
    attributes: &BTreeMap<String, PersistedValue>,
) -> Result<Desired, ProviderError> {
    let service_principal_id = match attributes.get("service_principal_id") {
        Some(PersistedValue::String(id)) if !id.is_empty() => id.clone(),
        _ => {
            return Err(invalid(
                "service_principal_id is required and must be a non-empty string",
            ));
        }
    };
    let is_active = match attributes.get("is_active") {
        None => true,
        Some(PersistedValue::Bool(value)) => *value,
        Some(_) => return Err(invalid("is_active must be a boolean")),
    };
    Ok(Desired {
        service_principal_id,
        is_active,
    })
}

fn check_identifier(identifier: &AppliedIdentifier) -> Result<(), ProviderError> {
    if identifier.as_str() == IDENTIFIER {
        Ok(())
    } else {
        Err(invalid(format!(
            "{ACTIVATION} identifier must be {IDENTIFIER:?}, got {:?}",
            identifier.as_str()
        )))
    }
}

pub(crate) fn read<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
) -> Result<ReadOutcome, ProviderError> {
    check_identifier(identifier)?;
    match provider.security_control().read_activation() {
        Ok(output) => Ok(ReadOutcome::Found {
            state: AppliedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: attributes(&output),
            },
        }),
        Err(error) if error.is_not_found() => Ok(ReadOutcome::NotFound { id: id.clone() }),
        Err(error) => Err(provider_error(ACTIVATION, &error)),
    }
}

pub(crate) fn create<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    request: CreateRequest,
    attempt: CreateAttempt,
) -> Result<CreateStep<crate::CreateToken>, CreateVerdict<crate::CreateToken>> {
    let desired = match desired(&request.resource.attributes) {
        Ok(desired) => desired,
        Err(error) => return Err(attempt.not_created(error)),
    };
    let client = provider.security_control();
    let created = client.create_activation(&ActivationCreateInput {
        service_principal_id: desired.service_principal_id.clone(),
    });
    let output = match created {
        Ok(output) => output,
        Err(error) if !error.outcome_unknown() => {
            return Err(attempt.not_created(provider_error(ACTIVATION, &error)));
        }
        Err(error) => {
            // The activation may exist now. Its identifier is fixed, so track
            // it and let the next refresh observe what the server holds.
            let issued = attempt.issued(identifier(), Sent::only(["service_principal_id"]));
            let observation = match read(provider, id, issued.identifier()) {
                Ok(outcome) => Observation::Read(outcome),
                Err(error) => Observation::ReadFailed(error),
            };
            return Err(issued.identifier_reported(observation, provider_error(ACTIVATION, &error)));
        }
    };
    // POST activates the project; a desired inactive activation needs a
    // follow-up PUT. The activation exists from here on either way.
    let output = if output.is_active == desired.is_active {
        output
    } else {
        let issued = attempt.issued(identifier(), Sent::only(["service_principal_id"]));
        match client.update_activation(&ActivationUpdateInput {
            service_principal_id: desired.service_principal_id,
            is_active: desired.is_active,
        }) {
            Ok(output) => return Ok(issued.succeeded(attributes(&output))),
            Err(error) => {
                let observation = match read(provider, id, issued.identifier()) {
                    Ok(outcome) => Observation::Read(outcome),
                    Err(error) => Observation::ReadFailed(error),
                };
                return Err(
                    issued.identifier_reported(observation, provider_error(ACTIVATION, &error))
                );
            }
        }
    };
    Ok(attempt
        .issued(identifier(), Sent::AllRequestAttributes)
        .succeeded(attributes(&output)))
}

pub(crate) fn update<T: Transport>(
    provider: &SakuraProvider<T>,
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    request: UpdateRequest,
) -> Result<carina_plugin_sdk::UpdateOutcome<Never>, ProviderError> {
    check_identifier(identifier)?;
    for op in &request.patch.ops {
        if !matches!(op.key(), "service_principal_id" | "is_active") {
            return Err(invalid(format!(
                "{} cannot be updated on {ACTIVATION}",
                op.key()
            )));
        }
    }
    let state = request.state_after_patch();
    let desired = persisted_desired(&state.attributes)?;
    let output = provider
        .security_control()
        .update_activation(&ActivationUpdateInput {
            service_principal_id: desired.service_principal_id,
            is_active: desired.is_active,
        })
        .map_err(|error| provider_error(ACTIVATION, &error))?;
    Ok(carina_plugin_sdk::UpdateOutcome::Done(
        carina_plugin_sdk::types::UpdateOutcome::Success {
            state: AppliedPersistedState {
                id: id.clone(),
                identifier: identifier.clone(),
                attributes: attributes(&output)
                    .into_iter()
                    .map(|(key, value)| (key, value.into()))
                    .collect(),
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
    check_identifier(identifier)?;
    let client = provider.security_control();
    let current = match client.read_activation() {
        Ok(current) => current,
        Err(error) if error.is_not_found() => return Ok(DeleteOutcome::Deleted),
        Err(error) => return Err(provider_error(ACTIVATION, &error)),
    };
    if current.is_active {
        client
            .update_activation(&ActivationUpdateInput {
                service_principal_id: current.service_principal_id,
                is_active: false,
            })
            .map_err(|error| provider_error(ACTIVATION, &error))?;
    }
    Ok(DeleteOutcome::Deleted)
}
