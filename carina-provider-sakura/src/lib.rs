//! SAKURA Cloud provider for Carina.
//!
//! The resources wrap the Security Control, SimpleMQ queue, KMS, Secret
//! Manager, Simple Notification and EventBus APIs. See `docs/design.md`.

#![allow(clippy::result_large_err)]

mod activation;
pub mod addon;
mod addon_resource;
pub mod apigw;
mod apigw_resource;
mod attrs;
mod automated_action;
pub mod cloudhsm;
mod cloudhsm_resource;
mod errors;
mod evaluation_rule;
pub mod eventbus;
mod eventbus_resource;
mod generated;
pub mod iam;
mod iam_group_membership;
mod iam_policy;
mod iam_resource;
pub mod kms;
mod kms_key;
pub mod monitoring_suite;
mod monitoring_suite_alert;
mod monitoring_suite_resource;
pub mod networking_suite;
mod networking_suite_resource;
mod object_storage_resource;
pub mod objectstorage;
pub mod openapi_runtime;
mod schema;
mod secret_manager_secret;
mod secret_manager_vault;
pub mod secretmanager;
pub mod security_control;
pub mod simple_mq_queue;
mod simple_mq_queue_resource;
pub mod simple_notification;
mod simple_notification_resource;
pub mod transport;

use carina_plugin_sdk::core::schema::{
    AssignabilityEdge, ReferenceForms, ValidatedConfigSchema, ValidatedResourceSchema,
};
use carina_plugin_sdk::types::*;
use carina_plugin_sdk::{
    CarinaProvider, CreateAttempt, CreateStep, CreateVerdict, DeleteOutcome, Never, Pending,
    PendingDelete, PhasedToken, PlanOp, Poll, PollRequest, PollVerdict, Resume, ResumeStep,
    ResumeVerdict, UpdateOutcome,
};
use std::collections::BTreeMap;
use transport::{BearerToken, HostTransport, Transport};

/// The provider name used in `.crn` files (`sakura.…`).
pub const PROVIDER_NAME: &str = "sakura";

/// Continuation of a create that has not settled yet.
///
/// Only Add-on deployments are asynchronous. The token carries nothing: the
/// identifier (`<resource_group_name>/<deployment_name>`) names the
/// deployment to check, and the host passes the request on every poll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CreateToken {
    /// An Add-on deployment is running.
    Deploying,
}

impl PhasedToken for CreateToken {
    type Operation = ();

    fn from_operation(_operation: ()) -> Self {
        Self::Deploying
    }

    fn into_operation(self) -> Result<(), Self> {
        Ok(())
    }

    fn operation(&self) -> Option<&()> {
        Some(&())
    }
}

/// The result of one resumed-create step.
pub(crate) type ResumeCreateStep = Result<ResumeStep<CreateToken>, ResumeVerdict<CreateToken>>;

/// Return the validated resource schemas exported by the provider.
pub fn resource_schemas() -> Vec<ValidatedResourceSchema> {
    vec![
        schema::activation(),
        schema::evaluation_rule(),
        schema::automated_action(),
        schema::simple_mq_queue(),
        schema::kms_key(),
        schema::secret_manager_vault(),
        schema::secret_manager_secret(),
        schema::simple_notification_destination(),
        schema::simple_notification_group(),
        schema::simple_notification_routing(),
        schema::eventbus_process_configuration(),
        schema::eventbus_schedule(),
        schema::eventbus_trigger(),
        schema::iam_project(),
        schema::iam_folder(),
        schema::iam_group(),
        schema::iam_group_membership(),
        schema::iam_service_principal(),
        schema::iam_service_principal_key(),
        schema::iam_policy(),
        schema::iam_organization_id_policy(),
        schema::object_storage_bucket(),
        schema::object_storage_bucket_encryption_config(),
        schema::object_storage_bucket_replication_config(),
        schema::object_storage_permission(),
        schema::apigw_subscription(),
        schema::apigw_service(),
        schema::apigw_route(),
        schema::apigw_group(),
        schema::apigw_user(),
        schema::apigw_domain(),
        schema::apigw_cert(),
        schema::apigw_oidc(),
        schema::monitoring_suite_log_storage(),
        schema::monitoring_suite_metric_storage(),
        schema::monitoring_suite_trace_storage(),
        schema::monitoring_suite_log_routing(),
        schema::monitoring_suite_metric_routing(),
        schema::monitoring_suite_alert_project(),
        schema::monitoring_suite_alert_rule(),
        schema::monitoring_suite_alert_log_measure_rule(),
        schema::monitoring_suite_alert_notification_target(),
        schema::monitoring_suite_alert_notification_routing(),
        schema::monitoring_suite_dashboard(),
        schema::cloudhsm_cloudhsm(),
        schema::cloudhsm_client(),
        schema::cloudhsm_license(),
        schema::cloudhsm_peer(),
        schema::networking_suite_subnet_group(),
        schema::networking_suite_subnet(),
        schema::networking_suite_address(),
        schema::addon_ai(),
        schema::addon_datalake(),
        schema::addon_dwh(),
        schema::addon_etl(),
        schema::addon_query(),
        schema::addon_search(),
        schema::addon_streaming(),
        schema::addon_cdn(),
        schema::addon_ddos(),
        schema::addon_waf(),
    ]
}

/// The SAKURA Cloud provider over a [`Transport`].
pub struct SakuraProvider<T = HostTransport> {
    transport: T,
    security_control_endpoint: String,
    simple_mq_queue_endpoint: String,
    kms_endpoint: String,
    secretmanager_endpoint: String,
    simple_notification_endpoint: String,
    eventbus_endpoint: String,
    iam_endpoint: String,
    object_storage_endpoint: String,
    apigw_endpoint: String,
    monitoring_suite_endpoint: String,
    cloudhsm_endpoint: String,
    networking_suite_endpoint: String,
    addon_endpoint: String,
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
            .with_simple_mq_queue_endpoint(transport::SAKUMOCK_E2E_SIMPLE_MQ_QUEUE_ENDPOINT)
            .with_kms_endpoint(transport::SAKUMOCK_E2E_KMS_ENDPOINT)
            .with_secretmanager_endpoint(transport::SAKUMOCK_E2E_SECRETMANAGER_ENDPOINT)
            .with_simple_notification_endpoint(transport::SAKUMOCK_E2E_SIMPLE_NOTIFICATION_ENDPOINT)
            .with_eventbus_endpoint(transport::SAKUMOCK_E2E_EVENTBUS_ENDPOINT)
            .with_iam_endpoint(transport::SAKUMOCK_E2E_IAM_ENDPOINT)
            .with_object_storage_endpoint(transport::SAKUMOCK_E2E_OBJECT_STORAGE_ENDPOINT)
            .with_apigw_endpoint(transport::SAKUMOCK_E2E_APIGW_ENDPOINT)
            .with_monitoring_suite_endpoint(transport::SAKUMOCK_E2E_MONITORING_SUITE_ENDPOINT)
            .with_cloudhsm_endpoint(transport::SAKUMOCK_E2E_CLOUDHSM_ENDPOINT)
            .with_networking_suite_endpoint(transport::SAKUMOCK_E2E_NETWORKING_SUITE_ENDPOINT)
            .with_addon_endpoint(transport::SAKUMOCK_E2E_ADDON_ENDPOINT)
    }
}

impl<T> std::fmt::Debug for SakuraProvider<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SakuraProvider")
            .field("security_control_endpoint", &self.security_control_endpoint)
            .field("simple_mq_queue_endpoint", &self.simple_mq_queue_endpoint)
            .field("kms_endpoint", &self.kms_endpoint)
            .field("secretmanager_endpoint", &self.secretmanager_endpoint)
            .field(
                "simple_notification_endpoint",
                &self.simple_notification_endpoint,
            )
            .field("eventbus_endpoint", &self.eventbus_endpoint)
            .field("iam_endpoint", &self.iam_endpoint)
            .field("object_storage_endpoint", &self.object_storage_endpoint)
            .field("apigw_endpoint", &self.apigw_endpoint)
            .field("monitoring_suite_endpoint", &self.monitoring_suite_endpoint)
            .field("cloudhsm_endpoint", &self.cloudhsm_endpoint)
            .field("networking_suite_endpoint", &self.networking_suite_endpoint)
            .field("addon_endpoint", &self.addon_endpoint)
            .finish_non_exhaustive()
    }
}

impl<T: Transport> SakuraProvider<T> {
    /// Build a provider that sends requests through `transport`.
    pub fn with_transport(transport: T) -> Self {
        Self {
            transport,
            security_control_endpoint: security_control::DEFAULT_ENDPOINT.into(),
            simple_mq_queue_endpoint: simple_mq_queue::DEFAULT_ENDPOINT.into(),
            kms_endpoint: kms::DEFAULT_ENDPOINT.into(),
            secretmanager_endpoint: secretmanager::DEFAULT_ENDPOINT.into(),
            simple_notification_endpoint: simple_notification::DEFAULT_ENDPOINT.into(),
            eventbus_endpoint: eventbus::DEFAULT_ENDPOINT.into(),
            iam_endpoint: iam::DEFAULT_ENDPOINT.into(),
            object_storage_endpoint: objectstorage::DEFAULT_ENDPOINT.into(),
            apigw_endpoint: apigw::DEFAULT_ENDPOINT.into(),
            monitoring_suite_endpoint: monitoring_suite::DEFAULT_ENDPOINT.into(),
            cloudhsm_endpoint: cloudhsm::DEFAULT_ENDPOINT.into(),
            networking_suite_endpoint: networking_suite::DEFAULT_ENDPOINT.into(),
            addon_endpoint: addon::DEFAULT_ENDPOINT.into(),
        }
    }

    /// Override the Security Control endpoint.
    pub fn with_security_control_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.security_control_endpoint = endpoint.into();
        self
    }

    /// Override the SimpleMQ queue endpoint.
    pub fn with_simple_mq_queue_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.simple_mq_queue_endpoint = endpoint.into();
        self
    }

    /// Override the KMS endpoint.
    pub fn with_kms_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.kms_endpoint = endpoint.into();
        self
    }

    /// Override the Secret Manager endpoint.
    pub fn with_secretmanager_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.secretmanager_endpoint = endpoint.into();
        self
    }

    /// Override the EventBus endpoint.
    pub fn with_eventbus_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.eventbus_endpoint = endpoint.into();
        self
    }

    pub(crate) fn eventbus(&self) -> eventbus::Client<'_, T> {
        eventbus::Client::new(&self.transport, &self.eventbus_endpoint)
    }

    /// Override the Simple Notification endpoint.
    /// Override the Object Storage API root (the federation and site
    /// APIs live under it).
    pub fn with_object_storage_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.object_storage_endpoint = endpoint.into();
        self
    }

    pub(crate) fn object_storage_root(&self) -> &str {
        &self.object_storage_endpoint
    }

    /// An Object Storage client for a base built from
    /// [`Self::object_storage_root`].
    pub(crate) fn object_storage<'a>(&'a self, endpoint: &'a str) -> objectstorage::Client<'a, T> {
        objectstorage::Client::new(&self.transport, endpoint)
    }

    /// Override the API Gateway endpoint.
    pub fn with_apigw_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.apigw_endpoint = endpoint.into();
        self
    }

    pub(crate) fn apigw(&self) -> apigw::Client<'_, T> {
        apigw::Client::new(&self.transport, &self.apigw_endpoint)
    }

    /// Override the Monitoring Suite endpoint.
    pub fn with_monitoring_suite_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.monitoring_suite_endpoint = endpoint.into();
        self
    }

    pub(crate) fn monitoring_suite(&self) -> monitoring_suite::Client<'_, T> {
        monitoring_suite::Client::new(&self.transport, &self.monitoring_suite_endpoint)
    }

    /// Override the CloudHSM endpoint.
    pub fn with_cloudhsm_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.cloudhsm_endpoint = endpoint.into();
        self
    }

    pub(crate) fn cloudhsm(&self) -> cloudhsm::Client<'_, T> {
        cloudhsm::Client::new(&self.transport, &self.cloudhsm_endpoint)
    }

    /// Override the Networking Suite endpoint.
    pub fn with_networking_suite_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.networking_suite_endpoint = endpoint.into();
        self
    }

    pub(crate) fn networking_suite(&self) -> networking_suite::Client<'_, T> {
        networking_suite::Client::new(&self.transport, &self.networking_suite_endpoint)
    }

    /// Override the Add-on endpoint.
    pub fn with_addon_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.addon_endpoint = endpoint.into();
        self
    }

    pub(crate) fn addon(&self) -> addon::Client<'_, T> {
        addon::Client::new(&self.transport, &self.addon_endpoint)
    }

    /// Override the IAM endpoint.
    pub fn with_iam_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.iam_endpoint = endpoint.into();
        self
    }

    pub(crate) fn iam(&self) -> iam::Client<'_, T> {
        iam::Client::new(&self.transport, &self.iam_endpoint)
    }

    pub fn with_simple_notification_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.simple_notification_endpoint = endpoint.into();
        self
    }

    pub(crate) fn simple_notification(&self) -> simple_notification::Client<'_, T> {
        simple_notification::Client::new(&self.transport, &self.simple_notification_endpoint)
    }

    pub(crate) fn kms(&self) -> kms::Client<'_, T> {
        kms::Client::new(&self.transport, &self.kms_endpoint)
    }

    pub(crate) fn secretmanager(&self) -> secretmanager::Client<'_, T> {
        secretmanager::Client::new(&self.transport, &self.secretmanager_endpoint)
    }

    pub(crate) fn security_control(&self) -> security_control::Client<'_, T> {
        security_control::Client::new(&self.transport, &self.security_control_endpoint)
    }

    pub(crate) fn simple_mq_queue(&self) -> simple_mq_queue::Client<'_, T> {
        simple_mq_queue::Client::new(&self.transport, &self.simple_mq_queue_endpoint)
    }
}

/// The provider block attribute carrying the SAKURA Cloud access token.
pub const ATTR_BEARER_TOKEN: &str = "bearer_token";

/// Read the access token from the provider block. Absent or empty means
/// none; requests then fail with a message naming the attribute.
fn bearer_token(attrs: &BTreeMap<String, Value>) -> Result<Option<BearerToken>, ProviderError> {
    match attrs.get(ATTR_BEARER_TOKEN) {
        None => Ok(None),
        Some(Value::String(token)) => Ok(BearerToken::new(token.clone())),
        Some(_) => Err(ProviderError::invalid_input(format!(
            "{ATTR_BEARER_TOKEN} must be a string"
        ))
        .for_provider(PROVIDER_NAME)),
    }
}

fn unknown_resource_type(resource_type: &str) -> ProviderError {
    ProviderError::invalid_input(format!("unknown resource type {resource_type}"))
        .for_provider(PROVIDER_NAME)
}

fn invalid_token(resource_type: &str) -> ProviderError {
    ProviderError::invalid_input(format!(
        "{resource_type} has no pending create the provider can continue"
    ))
    .for_provider(PROVIDER_NAME)
}

impl<T: Transport> CarinaProvider for SakuraProvider<T> {
    type CreateToken = CreateToken;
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
        bearer_token(attrs)?;
        Ok(())
    }

    fn initialize(
        &mut self,
        attrs: &BTreeMap<String, Value>,
    ) -> Result<ReferenceScope, ProviderError> {
        // Missing credentials are reported by the first request, so that
        // `validate` and `plan` without state work with no credentials.
        self.transport.configure(bearer_token(attrs)?);
        for (variable, endpoint) in [
            (
                security_control::ENDPOINT_ENV,
                &mut self.security_control_endpoint,
            ),
            (
                simple_mq_queue::ENDPOINT_ENV,
                &mut self.simple_mq_queue_endpoint,
            ),
            (kms::ENDPOINT_ENV, &mut self.kms_endpoint),
            (
                secretmanager::ENDPOINT_ENV,
                &mut self.secretmanager_endpoint,
            ),
            (
                simple_notification::ENDPOINT_ENV,
                &mut self.simple_notification_endpoint,
            ),
            (eventbus::ENDPOINT_ENV, &mut self.eventbus_endpoint),
            (iam::ENDPOINT_ENV, &mut self.iam_endpoint),
            (
                objectstorage::ENDPOINT_ENV,
                &mut self.object_storage_endpoint,
            ),
            (apigw::ENDPOINT_ENV, &mut self.apigw_endpoint),
            (
                monitoring_suite::ENDPOINT_ENV,
                &mut self.monitoring_suite_endpoint,
            ),
            (cloudhsm::ENDPOINT_ENV, &mut self.cloudhsm_endpoint),
            (
                networking_suite::ENDPOINT_ENV,
                &mut self.networking_suite_endpoint,
            ),
            (addon::ENDPOINT_ENV, &mut self.addon_endpoint),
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
        if let Some(kind) = simple_notification_resource::Kind::of(&id.resource_type) {
            return simple_notification_resource::read(self, kind, id, identifier);
        }
        if let Some(kind) = eventbus_resource::Kind::of(&id.resource_type) {
            return eventbus_resource::read(self, kind, id, identifier);
        }
        if id.resource_type == schema::IAM_GROUP_MEMBERSHIP {
            return iam_group_membership::read(self, id, identifier);
        }
        if let Some(kind) = iam_resource::Kind::of(&id.resource_type) {
            return iam_resource::read(self, kind, id, identifier);
        }
        if let Some(kind) = iam_policy::Kind::of(&id.resource_type) {
            return iam_policy::read(self, kind, id, identifier);
        }
        if let Some(kind) = object_storage_resource::Kind::of(&id.resource_type) {
            return object_storage_resource::read(self, kind, id, identifier);
        }
        if let Some(kind) = apigw_resource::Kind::of(&id.resource_type) {
            return apigw_resource::read(self, kind, id, identifier);
        }
        if let Some(kind) = monitoring_suite_resource::Kind::of(&id.resource_type) {
            return monitoring_suite_resource::read(self, kind, id, identifier);
        }
        if let Some(kind) = monitoring_suite_alert::Kind::of(&id.resource_type) {
            return monitoring_suite_alert::read(self, kind, id, identifier);
        }
        if let Some(kind) = cloudhsm_resource::Kind::of(&id.resource_type) {
            return cloudhsm_resource::read(self, kind, id, identifier);
        }
        if let Some(kind) = networking_suite_resource::Kind::of(&id.resource_type) {
            return networking_suite_resource::read(self, kind, id, identifier);
        }
        if let Some(kind) = addon_resource::Kind::of(&id.resource_type) {
            return addon_resource::read(self, kind, id, identifier);
        }
        match id.resource_type.as_str() {
            schema::ACTIVATION => activation::read(self, id, identifier),
            schema::EVALUATION_RULE => evaluation_rule::read(self, id, identifier),
            schema::AUTOMATED_ACTION => automated_action::read(self, id, identifier),
            schema::SIMPLE_MQ_QUEUE => simple_mq_queue_resource::read(self, id, identifier),
            schema::KMS_KEY => kms_key::read(self, id, identifier),
            schema::SECRET_MANAGER_VAULT => secret_manager_vault::read(self, id, identifier),
            schema::SECRET_MANAGER_SECRET => secret_manager_secret::read(self, id, identifier),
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
    ) -> Result<CreateStep<CreateToken>, CreateVerdict<CreateToken>> {
        if let Some(kind) = simple_notification_resource::Kind::of(&id.resource_type) {
            return simple_notification_resource::create(self, kind, request, attempt);
        }
        if let Some(kind) = eventbus_resource::Kind::of(&id.resource_type) {
            return eventbus_resource::create(self, kind, id, request, attempt);
        }
        if id.resource_type == schema::IAM_GROUP_MEMBERSHIP {
            return iam_group_membership::create(self, request, attempt);
        }
        if let Some(kind) = iam_resource::Kind::of(&id.resource_type) {
            return iam_resource::create(self, kind, id, request, attempt);
        }
        if let Some(kind) = iam_policy::Kind::of(&id.resource_type) {
            return iam_policy::create(self, kind, request, attempt);
        }
        if let Some(kind) = object_storage_resource::Kind::of(&id.resource_type) {
            return object_storage_resource::create(self, kind, request, attempt);
        }
        if let Some(kind) = apigw_resource::Kind::of(&id.resource_type) {
            return apigw_resource::create(self, kind, id, request, attempt);
        }
        if let Some(kind) = monitoring_suite_resource::Kind::of(&id.resource_type) {
            return monitoring_suite_resource::create(self, kind, id, request, attempt);
        }
        if let Some(kind) = monitoring_suite_alert::Kind::of(&id.resource_type) {
            return monitoring_suite_alert::create(self, kind, id, request, attempt);
        }
        if let Some(kind) = cloudhsm_resource::Kind::of(&id.resource_type) {
            return cloudhsm_resource::create(self, kind, id, request, attempt);
        }
        if let Some(kind) = networking_suite_resource::Kind::of(&id.resource_type) {
            return networking_suite_resource::create(self, kind, id, request, attempt);
        }
        if let Some(kind) = addon_resource::Kind::of(&id.resource_type) {
            return addon_resource::create(self, kind, request, attempt);
        }
        match id.resource_type.as_str() {
            schema::ACTIVATION => activation::create(self, id, request, attempt),
            schema::EVALUATION_RULE => evaluation_rule::create(self, id, request, attempt),
            schema::AUTOMATED_ACTION => automated_action::create(self, id, request, attempt),
            schema::SIMPLE_MQ_QUEUE => simple_mq_queue_resource::create(self, id, request, attempt),
            schema::KMS_KEY => kms_key::create(self, id, request, attempt),
            schema::SECRET_MANAGER_VAULT => {
                secret_manager_vault::create(self, id, request, attempt)
            }
            schema::SECRET_MANAGER_SECRET => {
                secret_manager_secret::create(self, id, request, attempt)
            }
            other => Err(attempt.not_created(unknown_resource_type(other))),
        }
    }

    fn poll_create(
        &self,
        id: &ResourceId,
        _request: CreateRequest,
        poll: Poll<CreateToken>,
        _poll_request: PollRequest,
    ) -> Result<CreateStep<CreateToken>, PollVerdict<CreateToken>> {
        let issued = match poll {
            Poll::Issued(issued, CreateToken::Deploying) => issued,
            Poll::Unissued(attempt, ()) => {
                return Err(attempt.not_created(invalid_token(&id.resource_type)));
            }
        };
        match addon_resource::Kind::of(&id.resource_type) {
            Some(kind) => addon_resource::poll(self, kind, issued),
            None => Err(issued.no_resource(invalid_token(&id.resource_type)).into()),
        }
    }

    fn resume_create(
        &self,
        id: &ResourceId,
        _request: CreateRequest,
        resume: Resume<CreateToken>,
        _poll_request: PollRequest,
    ) -> ResumeCreateStep {
        let resumed = match resume {
            Resume::Issued(resumed, CreateToken::Deploying) => resumed,
            Resume::Unissued(attempt, ()) => {
                return Err(attempt.not_created(invalid_token(&id.resource_type)));
            }
        };
        match addon_resource::Kind::of(&id.resource_type) {
            Some(kind) => addon_resource::resume(self, kind, id, resumed),
            None => Err(resumed.no_resource(invalid_token(&id.resource_type))),
        }
    }

    fn update(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        request: UpdateRequest,
    ) -> Result<UpdateOutcome<Never>, ProviderError> {
        if let Some(kind) = simple_notification_resource::Kind::of(&id.resource_type) {
            return simple_notification_resource::update(self, kind, id, identifier, request);
        }
        if let Some(kind) = eventbus_resource::Kind::of(&id.resource_type) {
            return eventbus_resource::update(self, kind, id, identifier, request);
        }
        if id.resource_type == schema::IAM_GROUP_MEMBERSHIP {
            return iam_group_membership::update(self, id, identifier, request);
        }
        if let Some(kind) = iam_resource::Kind::of(&id.resource_type) {
            return iam_resource::update(self, kind, id, identifier, request);
        }
        if let Some(kind) = iam_policy::Kind::of(&id.resource_type) {
            return iam_policy::update(self, kind, id, identifier, request);
        }
        if let Some(kind) = object_storage_resource::Kind::of(&id.resource_type) {
            return object_storage_resource::update(self, kind, id, identifier, request);
        }
        if let Some(kind) = apigw_resource::Kind::of(&id.resource_type) {
            return apigw_resource::update(self, kind, id, identifier, request);
        }
        if let Some(kind) = monitoring_suite_resource::Kind::of(&id.resource_type) {
            return monitoring_suite_resource::update(self, kind, id, identifier, request);
        }
        if let Some(kind) = monitoring_suite_alert::Kind::of(&id.resource_type) {
            return monitoring_suite_alert::update(self, kind, id, identifier, request);
        }
        if let Some(kind) = cloudhsm_resource::Kind::of(&id.resource_type) {
            return cloudhsm_resource::update(self, kind, id, identifier, request);
        }
        if let Some(kind) = networking_suite_resource::Kind::of(&id.resource_type) {
            return networking_suite_resource::update(self, kind, id, identifier, request);
        }
        if addon_resource::Kind::of(&id.resource_type).is_some() {
            return Err(attrs::invalid(format!(
                "{} cannot be updated; every argument replaces it",
                id.resource_type
            )));
        }
        match id.resource_type.as_str() {
            schema::ACTIVATION => activation::update(self, id, identifier, request),
            schema::EVALUATION_RULE => evaluation_rule::update(self, id, identifier, request),
            schema::AUTOMATED_ACTION => automated_action::update(self, id, identifier, request),
            schema::SIMPLE_MQ_QUEUE => {
                simple_mq_queue_resource::update(self, id, identifier, request)
            }
            schema::KMS_KEY => kms_key::update(self, id, identifier, request),
            schema::SECRET_MANAGER_VAULT => {
                secret_manager_vault::update(self, id, identifier, request)
            }
            schema::SECRET_MANAGER_SECRET => {
                secret_manager_secret::update(self, id, identifier, request)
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
        if let Some(kind) = simple_notification_resource::Kind::of(&id.resource_type) {
            return simple_notification_resource::delete(self, kind, identifier);
        }
        if let Some(kind) = eventbus_resource::Kind::of(&id.resource_type) {
            return eventbus_resource::delete(self, kind, identifier);
        }
        if id.resource_type == schema::IAM_GROUP_MEMBERSHIP {
            return iam_group_membership::delete(self, identifier);
        }
        if let Some(kind) = iam_resource::Kind::of(&id.resource_type) {
            return iam_resource::delete(self, kind, identifier);
        }
        if let Some(kind) = iam_policy::Kind::of(&id.resource_type) {
            return iam_policy::delete(self, kind, identifier);
        }
        if let Some(kind) = object_storage_resource::Kind::of(&id.resource_type) {
            return object_storage_resource::delete(self, kind, identifier);
        }
        if let Some(kind) = apigw_resource::Kind::of(&id.resource_type) {
            return apigw_resource::delete(self, kind, identifier);
        }
        if let Some(kind) = monitoring_suite_resource::Kind::of(&id.resource_type) {
            return monitoring_suite_resource::delete(self, kind, identifier);
        }
        if let Some(kind) = monitoring_suite_alert::Kind::of(&id.resource_type) {
            return monitoring_suite_alert::delete(self, kind, identifier);
        }
        if let Some(kind) = cloudhsm_resource::Kind::of(&id.resource_type) {
            return cloudhsm_resource::delete(self, kind, identifier);
        }
        if let Some(kind) = networking_suite_resource::Kind::of(&id.resource_type) {
            return networking_suite_resource::delete(self, kind, identifier);
        }
        if let Some(kind) = addon_resource::Kind::of(&id.resource_type) {
            return addon_resource::delete(self, kind, identifier);
        }
        match id.resource_type.as_str() {
            schema::ACTIVATION => activation::delete(self, id, identifier, request),
            schema::EVALUATION_RULE => evaluation_rule::delete(self, id, identifier, request),
            schema::AUTOMATED_ACTION => automated_action::delete(self, id, identifier, request),
            schema::SIMPLE_MQ_QUEUE => {
                simple_mq_queue_resource::delete(self, id, identifier, request)
            }
            schema::KMS_KEY => kms_key::delete(self, id, identifier, request),
            schema::SECRET_MANAGER_VAULT => {
                secret_manager_vault::delete(self, id, identifier, request)
            }
            schema::SECRET_MANAGER_SECRET => {
                secret_manager_secret::delete(self, id, identifier, request)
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
