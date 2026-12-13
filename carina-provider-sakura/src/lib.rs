//! SAKURA Cloud provider for Carina.
//!
//! The resources wrap the Security Control and SimpleMQ queue APIs. See
//! `docs/design.md`.

#![allow(clippy::result_large_err)]

mod activation;
mod attrs;
mod automated_action;
pub mod credentials;
mod errors;
mod evaluation_rule;
mod generated;
pub mod openapi_runtime;
mod schema;
pub mod security_control;
pub mod simplemq_queue;
mod simplemq_queue_resource;
pub mod transport;

use carina_plugin_sdk::core::schema::{
    AssignabilityEdge, ReferenceForms, ValidatedConfigSchema, ValidatedResourceSchema,
};
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{
    CarinaProvider, CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Pending,
    PendingDelete, PlanOp, Poll, PollRequest, PollVerdict, Resume, ResumeStep, ResumeVerdict,
    UpdateOutcome,
};
use std::collections::BTreeMap;
use transport::{HostTransport, Transport};

/// The provider name used in `.crn` files (`sakura.…`).
pub const PROVIDER_NAME: &str = "sakura";

/// Return the validated resource schemas exported by the provider.
pub fn resource_schemas() -> Vec<ValidatedResourceSchema> {
    vec![
        schema::activation(),
        schema::evaluation_rule(),
        schema::automated_action(),
        schema::simplemq_queue(),
    ]
}

/// The SAKURA Cloud provider over a [`Transport`].
pub struct SakuraProvider<T = HostTransport> {
    transport: T,
    security_control_endpoint: String,
    simplemq_queue_endpoint: String,
}

impl Default for SakuraProvider<HostTransport> {
    fn default() -> Self {
        Self::with_transport(HostTransport::default())
    }
}

/// The provider over the test-only sakumock transport (`sakumock-e2e`).
#[cfg(all(feature = "sakumock-e2e", target_arch = "wasm32"))]
pub type SakumockE2eProvider = SakuraProvider<transport::SakumockE2eTransport>;

#[cfg(all(feature = "sakumock-e2e", target_arch = "wasm32"))]
impl Default for SakumockE2eProvider {
    fn default() -> Self {
        Self::with_transport(transport::SakumockE2eTransport::default())
            .with_security_control_endpoint(transport::SAKUMOCK_E2E_SECURITY_CONTROL_ENDPOINT)
            .with_simplemq_queue_endpoint(transport::SAKUMOCK_E2E_SIMPLEMQ_QUEUE_ENDPOINT)
    }
}

impl<T> std::fmt::Debug for SakuraProvider<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SakuraProvider")
            .field("security_control_endpoint", &self.security_control_endpoint)
            .field("simplemq_queue_endpoint", &self.simplemq_queue_endpoint)
            .finish_non_exhaustive()
    }
}

impl<T: Transport> SakuraProvider<T> {
    /// Build a provider that sends requests through `transport`.
    pub fn with_transport(transport: T) -> Self {
        Self {
            transport,
            security_control_endpoint: security_control::DEFAULT_ENDPOINT.into(),
            simplemq_queue_endpoint: simplemq_queue::DEFAULT_ENDPOINT.into(),
        }
    }

    /// Override the Security Control endpoint.
    pub fn with_security_control_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.security_control_endpoint = endpoint.into();
        self
    }

    /// Override the SimpleMQ queue endpoint.
    pub fn with_simplemq_queue_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.simplemq_queue_endpoint = endpoint.into();
        self
    }

    pub(crate) fn security_control(&self) -> security_control::Client<'_, T> {
        security_control::Client::new(&self.transport, &self.security_control_endpoint)
    }

    pub(crate) fn simplemq_queue(&self) -> simplemq_queue::Client<'_, T> {
        simplemq_queue::Client::new(&self.transport, &self.simplemq_queue_endpoint)
    }
}

fn unknown_resource_type(resource_type: &str) -> ProviderError {
    ProviderError::invalid_input(format!("unknown resource type {resource_type}"))
        .for_provider(PROVIDER_NAME)
}

impl<T: Transport> CarinaProvider for SakuraProvider<T> {
    type CreateToken = Never;
    type UpdateToken = Never;
    type DeleteToken = Never;

    fn info(&self) -> ProviderInfo {
        ProviderInfo {
            name: PROVIDER_NAME.into(),
            display_name: "SAKURA Cloud".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            capabilities: self.capabilities(),
        }
    }

    fn schemas(&self) -> Vec<ValidatedResourceSchema> {
        resource_schemas()
    }

    fn reference_forms(&self) -> ReferenceForms {
        ReferenceForms::new()
    }

    fn assignability_edges(&self) -> Vec<AssignabilityEdge> {
        Vec::new()
    }

    fn provider_config_attribute_types(&self) -> ValidatedConfigSchema {
        schema::provider_config()
    }

    fn validate_config(&self, attrs: &BTreeMap<String, Value>) -> Result<(), ProviderError> {
        credentials::ServicePrincipalKey::from_attributes(attrs)?;
        Ok(())
    }

    fn initialize(
        &mut self,
        attrs: &BTreeMap<String, Value>,
    ) -> Result<ReferenceScope, ProviderError> {
        // Missing credentials are reported by the first request, so that
        // `validate` and `plan` without state work with no credentials.
        self.transport
            .configure(credentials::ServicePrincipalKey::from_attributes(attrs)?);
        for (variable, endpoint) in [
            (
                security_control::ENDPOINT_ENV,
                &mut self.security_control_endpoint,
            ),
            (
                simplemq_queue::ENDPOINT_ENV,
                &mut self.simplemq_queue_endpoint,
            ),
        ] {
            if let Ok(value) = std::env::var(variable)
                && !value.is_empty()
            {
                *endpoint = value;
            }
        }
        Ok(ReferenceScope::Unavailable)
    }

    fn read(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        _request: ReadRequest,
    ) -> Result<ReadOutcome, ProviderError> {
        match id.resource_type.as_str() {
            schema::ACTIVATION => activation::read(self, id, identifier),
            schema::EVALUATION_RULE => evaluation_rule::read(self, id, identifier),
            schema::AUTOMATED_ACTION => automated_action::read(self, id, identifier),
            schema::SIMPLEMQ_QUEUE => simplemq_queue_resource::read(self, id, identifier),
            other => Err(unknown_resource_type(other)),
        }
    }

    fn read_data_source(&self, _resource: &Resource) -> Result<State, ProviderError> {
        Err(
            ProviderError::invalid_input("sakura has no data sources yet")
                .for_provider(PROVIDER_NAME),
        )
    }

    fn create(
        &self,
        id: &ResourceId,
        request: CreateRequest,
        attempt: CreateAttempt,
    ) -> Result<CreateStep<Never>, CreateVerdict<Never>> {
        match id.resource_type.as_str() {
            schema::ACTIVATION => activation::create(self, id, request, attempt),
            schema::EVALUATION_RULE => evaluation_rule::create(self, id, request, attempt),
            schema::AUTOMATED_ACTION => automated_action::create(self, id, request, attempt),
            schema::SIMPLEMQ_QUEUE => simplemq_queue_resource::create(self, id, request, attempt),
            other => Err(attempt.not_created(unknown_resource_type(other))),
        }
    }

    fn poll_create(
        &self,
        _id: &ResourceId,
        _request: CreateRequest,
        poll: Poll<Never>,
        _poll_request: PollRequest,
    ) -> Result<CreateStep<Never>, PollVerdict<Never>> {
        match poll {
            Poll::Unissued(_, token) | Poll::Issued(_, token) => match token {},
        }
    }

    fn resume_create(
        &self,
        _id: &ResourceId,
        _request: CreateRequest,
        resume: Resume<Never>,
        _poll_request: PollRequest,
    ) -> Result<ResumeStep<Never>, ResumeVerdict<Never>> {
        match resume {
            Resume::Unissued(_, token) | Resume::Issued(_, token) => match token {},
        }
    }

    fn update(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        request: UpdateRequest,
    ) -> Result<UpdateOutcome<Never>, ProviderError> {
        match id.resource_type.as_str() {
            schema::ACTIVATION => activation::update(self, id, identifier, request),
            schema::EVALUATION_RULE => evaluation_rule::update(self, id, identifier, request),
            schema::AUTOMATED_ACTION => automated_action::update(self, id, identifier, request),
            schema::SIMPLEMQ_QUEUE => {
                simplemq_queue_resource::update(self, id, identifier, request)
            }
            other => Err(unknown_resource_type(other)),
        }
    }

    fn poll_update(
        &self,
        _id: &ResourceId,
        _identifier: &AppliedIdentifier,
        _request: UpdateRequest,
        pending: Pending<Never>,
        _poll_request: PollRequest,
    ) -> Result<UpdateOutcome<Never>, ProviderError> {
        match pending.token {}
    }

    fn delete(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        request: DeleteRequest,
    ) -> Result<DeleteOutcome<Never>, ProviderError> {
        match id.resource_type.as_str() {
            schema::ACTIVATION => activation::delete(self, id, identifier, request),
            schema::EVALUATION_RULE => evaluation_rule::delete(self, id, identifier, request),
            schema::AUTOMATED_ACTION => automated_action::delete(self, id, identifier, request),
            schema::SIMPLEMQ_QUEUE => {
                simplemq_queue_resource::delete(self, id, identifier, request)
            }
            other => Err(unknown_resource_type(other)),
        }
    }

    fn poll_delete(
        &self,
        _id: &ResourceId,
        _identifier: &AppliedIdentifier,
        _request: DeleteRequest,
        pending: PendingDelete<Never>,
    ) -> Result<DeleteOutcome<Never>, ProviderError> {
        match pending.token {}
    }

    fn required_permissions(
        &self,
        _id: &ResourceId,
        _op: PlanOp,
    ) -> Result<Vec<String>, ProviderError> {
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests;
