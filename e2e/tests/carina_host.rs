//! The built provider component, loaded by Carina's real plugin host and
//! driven against sakumock.
//!
//! What this covers that the native tests in `carina-provider-sakura/tests/`
//! do not: the `wasm32-wasip2` component itself, the WIT boundary, schema
//! export and admission by the host, the host's request preparation from
//! `carina-core` values, egress policy, and the real wasi:http transport.
//!
//! What it does not cover: SAKURA Cloud authentication. Carina cannot pass
//! SAKURA Cloud credentials to a provider yet, so the component under test
//! is built with the test-only `sakumock-e2e` feature, which sends a dummy
//! bearer token (see `carina-provider-sakura/src/transport.rs`). The host
//! reaches sakumock through its integration-test HTTP route, which maps
//! `secure.sakura.ad.jp:18951` to a loopback port.
//!
//! The component path comes from `SAKURA_E2E_WASM`, and sakumock from
//! `SAKUMOCK_BIN` or `PATH`. `mise run e2e` builds and sets both.

use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use carina_core::executor::{
    ModuleConstraintGate, ProviderPreparationContext, dispatch_create_for_writeback,
    dispatch_delete, dispatch_update, prepare_create_request, prepare_update_request,
};
use carina_core::provider::{
    AppliedIdentifier, BoxFuture, HostProvider, InitializedProvider, ProviderFactory, ReadOutcome,
    ReadRequest,
};
use carina_core::resource::{
    ConcreteValue, Directives, Resource, ResourceId, SnapshotState as State, Value,
};
use carina_core::schema::SchemaRegistry;
use carina_core::test_utils::provider_text::InitializeFixture;
use carina_plugin_host::WasmProviderFactory;
use carina_provider_resolver::{
    LockFile, ProviderLoadIdentity, ProviderTrustClass, VerifiedEgressDeclaration, VerifiedLoad,
};

const PROVIDER: &str = "sakura";
const ROUTED_HOST: &str = "secure.sakura.ad.jp";
/// Must match `SAKUMOCK_E2E_ENDPOINT` in the provider.
const SAKUMOCK_PORT: u16 = 18951;

// -- Harness ------------------------------------------------------------------

struct Sakumock(Child);

impl Drop for Sakumock {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start_sakumock() -> (Sakumock, SocketAddr) {
    let binary = std::env::var_os("SAKUMOCK_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("sakumock"));
    let addr: SocketAddr = ([127, 0, 0, 1], SAKUMOCK_PORT).into();
    let child = Command::new(binary)
        .args(["security-control", "--addr", &addr.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start sakumock (set SAKUMOCK_BIN or put sakumock on PATH)");
    let deadline = Instant::now() + Duration::from_secs(20);
    while TcpStream::connect(addr).is_err() {
        assert!(
            Instant::now() < deadline,
            "sakumock did not start on {addr}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    (Sakumock(child), addr)
}

fn component_path() -> PathBuf {
    std::env::var_os("SAKURA_E2E_WASM")
        .map(PathBuf::from)
        .expect("set SAKURA_E2E_WASM to a component built with --features sakumock-e2e")
}

struct NoAwsCredentials;

impl carina_plugin_host::AwsCredentialProvisioner for NoAwsCredentials {
    fn provision(
        &self,
    ) -> BoxFuture<
        '_,
        Result<
            Arc<dyn carina_plugin_host::AwsCredentialSource>,
            carina_plugin_host::AwsCredentialError,
        >,
    > {
        Box::pin(async { panic!("the SAKURA provider must not ask for AWS credentials") })
    }
}

/// Consent to the component's declared egress, as `carina init` would.
fn consented_egress(
    load: &VerifiedLoad,
    lock_dir: &std::path::Path,
) -> carina_provider_resolver::LockedEgress {
    let declaration = VerifiedEgressDeclaration::read(load).expect("egress declaration");
    let hosts = declaration
        .patterns()
        .iter()
        .map(|pattern| format!("    {:?},", pattern.to_string()))
        .collect::<Vec<_>>()
        .join("\n");
    let lock = format!(
        "version = 5\n\n[[provider]]\nname = \"sakura\"\nsource = {:?}\nmode = \"file\"\nsha256 = {:?}\n\n[provider.egress]\nconsent = \"explicit\"\nhosts = [\n{hosts}\n]\n",
        declaration.source().to_string(),
        declaration.sha256().as_str(),
    );
    std::fs::write(lock_dir.join("carina-providers.lock"), lock).expect("write egress lock");
    let dir = carina_core::paths::ResolvedPath::new(lock_dir).unwrap();
    LockFile::load(&dir)
        .expect("load egress lock")
        .expect("egress lock exists")
        .locked_egress(&declaration, &dir)
        .expect("egress consent")
}

struct Host {
    _factories: Vec<Box<dyn ProviderFactory>>,
    provider: InitializedProvider,
    schemas: SchemaRegistry,
    _cache: tempfile::TempDir,
}

async fn load_host(sakumock: SocketAddr) -> Host {
    let cache = tempfile::tempdir().expect("cache dir");
    let bytes = std::fs::read(component_path()).expect("read the component");
    let load = VerifiedLoad::for_test(
        &bytes,
        ProviderLoadIdentity::for_test(PROVIDER, ProviderTrustClass::Untrusted),
    );
    let egress = consented_egress(&load, cache.path());
    let factory = WasmProviderFactory::from_bytes_with_cache_dir_and_egress(
        load,
        &carina_plugin_host::test_utils::compiled_wasm_cache_dir(cache.path()),
        Some(&egress),
        &NoAwsCredentials,
        &mut carina_plugin_host::WasmLoadNoticeSink::new(|_| {}),
    )
    .await
    .expect("Carina's host loads the component")
    .with_http_test_route(ROUTED_HOST, sakumock);

    let config = provider_config();
    let ready = carina_core::executor::prepare_provider_ready_config(&factory, &config)
        .expect("provider config passes preparation");
    let provider = factory
        .initialize_fixture(None, &ready)
        .await
        .expect("the component initializes");
    let factories: Vec<Box<dyn ProviderFactory>> = vec![Box::new(factory)];
    let schemas = carina_core::provider::collect_schemas(&factories);
    Host {
        _factories: factories,
        provider,
        schemas,
        _cache: cache,
    }
}

fn provider_config() -> carina_core::parser::ResolvedProviderConfig {
    let mut parsed = carina_core::parser::ExpandedInferredFile::default();
    parsed.providers = vec![carina_core::parser::ProviderConfig {
        name: PROVIDER.to_string(),
        attributes: indexmap::IndexMap::<String, Value>::new()
            .try_into()
            .unwrap(),
        default_tags: Default::default(),
        source: None,
        version: None,
        revision: None,
        unresolved_attributes: Default::default(),
        binding: None,
    }];
    carina_core::validation::deferred_types::with_session_for_test(
        &carina_core::parser::ProviderContext::new(carina_core::EnvironmentSnapshot::empty()),
        |session| {
            carina_core::parser::resolve_provider_attributes_with_remote(
                &parsed,
                &BTreeMap::new(),
                session,
            )
        },
    )
    .expect("provider config resolves")
    .iter()
    .next()
    .expect("provider config exists")
    .clone()
}

impl Host {
    fn provider(&self) -> &dyn HostProvider {
        self.provider.provider()
    }

    async fn with_preparation<T>(
        &self,
        run: impl AsyncFnOnce(&ProviderPreparationContext<'_>) -> T,
    ) -> T {
        let bindings = carina_core::binding_index::ResolvedBindings::default();
        let module_gate = ModuleConstraintGate::from_live_compositions(&[]);
        let provider_types = carina_core::test_utils::loaded_fixture_snapshot(self.schemas.clone());
        carina_core::validation::deferred_types::with_session_for_test_async(
            provider_types.provider_context(),
            async |type_checks| {
                let preparation = ProviderPreparationContext::for_test(
                    &bindings,
                    &module_gate,
                    &[],
                    &carina_core::provider::NoopNormalizer,
                    &self.schemas,
                    type_checks,
                );
                run(&preparation).await
            },
        )
        .await
    }

    async fn create(&self, resource: Resource) -> (AppliedIdentifier, State) {
        let request = self
            .with_preparation(async |preparation| {
                prepare_create_request(resource, preparation).await
            })
            .await
            .expect("the host prepares the create request");
        let permit =
            carina_core::replacement::create_permit_with_schemas_for_test(request, &self.schemas);
        let (create, _cancellation) = dispatch_create_for_writeback(self.provider(), permit);
        let writeback = create.await.expect("create succeeds through the host");
        (writeback.identifier, writeback.state)
    }

    async fn read(&self, id: &ResourceId, identifier: &AppliedIdentifier) -> Option<State> {
        match self
            .provider()
            .read(id, identifier, ReadRequest)
            .await
            .expect("read succeeds through the host")
        {
            ReadOutcome::Found { state } => Some(state.into_state_for_writeback()),
            ReadOutcome::NotFound { .. } => None,
        }
    }

    async fn update(
        &self,
        identifier: &AppliedIdentifier,
        desired: Resource,
        from: &State,
        changed: &[&str],
    ) {
        let changed: Vec<String> = changed.iter().map(|key| key.to_string()).collect();
        let request = self
            .with_preparation(async |preparation| {
                prepare_update_request(desired, from.clone(), &changed, preparation).await
            })
            .await
            .expect("the host prepares the update request");
        let permit = carina_core::replacement::update_permit_with_schemas_for_test(
            identifier.clone(),
            request,
            &self.schemas,
        );
        dispatch_update(self.provider(), permit)
            .await
            .expect("update succeeds through the host");
    }

    async fn delete(&self, id: &ResourceId, identifier: &AppliedIdentifier) {
        let permit = carina_core::executor::delete_permit_for_test(
            id.clone(),
            identifier.clone(),
            Directives::default(),
        );
        dispatch_delete(self.provider(), permit, &self.schemas)
            .await
            .expect("delete succeeds through the host");
    }
}

// -- Values -------------------------------------------------------------------

fn string(value: &str) -> Value {
    Value::Concrete(ConcreteValue::String(value.into()))
}

/// An enum value as the DSL writes it: a bare snake_case identifier.
fn enum_identifier(value: &str) -> Value {
    Value::Concrete(ConcreteValue::EnumIdentifier(
        carina_core::resource::RawEnumIdentifier::parse(value),
    ))
}

fn boolean(value: bool) -> Value {
    Value::Concrete(ConcreteValue::Bool(value))
}

fn strings(values: &[&str]) -> Value {
    Value::Concrete(ConcreteValue::List(
        values.iter().map(|value| string(value)).collect(),
    ))
}

fn block(fields: &[(&str, Value)]) -> Value {
    Value::Concrete(ConcreteValue::Map(
        fields
            .iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect(),
    ))
}

fn resource(resource_type: &str, name: &'static str, attributes: &[(&str, Value)]) -> Resource {
    let mut resource = Resource::from_id(ResourceId::with_provider_identity(
        PROVIDER,
        resource_type,
        name,
        None,
    ));
    for (key, value) in attributes {
        resource.attributes.insert(key.to_string(), value.clone());
    }
    resource
}

fn attribute(state: &State, key: &str) -> String {
    format!("{:?}", state.attributes.get(key))
}

// -- The test -----------------------------------------------------------------

/// One test, because the component's sakumock endpoint uses a fixed port.
#[tokio::test(flavor = "multi_thread")]
async fn security_control_resources_through_carina_host() {
    let (_sakumock, addr) = start_sakumock();
    let host = load_host(addr).await;

    // The host admitted every exported schema.
    for resource_type in [
        "security_control.Activation",
        "security_control.EvaluationRule",
        "security_control.AutomatedAction",
    ] {
        assert!(
            host.schemas
                .get(
                    PROVIDER,
                    resource_type,
                    carina_core::schema::SchemaKind::Resource
                )
                .is_some(),
            "{resource_type} schema must be admitted by the host"
        );
    }

    // Activation: create, read, update, delete (turns it off).
    let activation = resource(
        "security_control.Activation",
        "activation",
        &[("service_principal_id", string("100"))],
    );
    let id = activation.id.clone();
    let (identifier, created) = host.create(activation).await;
    assert_eq!(identifier.as_str(), "activation");
    assert!(attribute(&created, "is_active").contains("true"));
    let read = host
        .read(&id, &identifier)
        .await
        .expect("activation exists");
    assert!(attribute(&read, "automated_action_limit").contains("Int"));
    host.update(
        &identifier,
        resource(
            "security_control.Activation",
            "activation",
            &[("service_principal_id", string("200"))],
        ),
        &read,
        &["service_principal_id"],
    )
    .await;
    let read = host
        .read(&id, &identifier)
        .await
        .expect("activation exists");
    assert!(attribute(&read, "service_principal_id").contains("200"));

    // EvaluationRule: create (configure), update, delete (disable).
    let rule = resource(
        "security_control.EvaluationRule",
        "no_public_servers",
        &[
            ("evaluation_rule_id", enum_identifier("server_no_public_ip")),
            ("service_principal_id", string("100")),
            ("zones", strings(&["is1a", "tk1a"])),
        ],
    );
    let rule_id = rule.id.clone();
    let (rule_identifier, created) = host.create(rule).await;
    assert_eq!(rule_identifier.as_str(), "server-no-public-ip");
    assert!(attribute(&created, "zones").contains("tk1a"));
    let read = host
        .read(&rule_id, &rule_identifier)
        .await
        .expect("rule exists");
    host.update(
        &rule_identifier,
        resource(
            "security_control.EvaluationRule",
            "no_public_servers",
            &[
                ("evaluation_rule_id", enum_identifier("server_no_public_ip")),
                ("service_principal_id", string("100")),
                ("zones", strings(&["is1a"])),
            ],
        ),
        &read,
        &["zones"],
    )
    .await;
    let read = host
        .read(&rule_id, &rule_identifier)
        .await
        .expect("rule exists");
    assert!(!attribute(&read, "zones").contains("tk1a"));
    host.delete(&rule_id, &rule_identifier).await;
    let read = host
        .read(&rule_id, &rule_identifier)
        .await
        .expect("rules cannot be removed");
    assert!(attribute(&read, "is_enabled").contains("false"));

    // AutomatedAction: create, switch to a workflow, delete.
    let action = resource(
        "security_control.AutomatedAction",
        "notify",
        &[
            ("name", string("notify")),
            ("execution_condition", string("true")),
            (
                "simple_notification",
                block(&[
                    ("service_principal_id", string("100")),
                    ("notification_group_id", string("200")),
                ]),
            ),
        ],
    );
    let action_id = action.id.clone();
    let (action_identifier, created) = host.create(action).await;
    assert!(attribute(&created, "automated_action_id").contains(action_identifier.as_str()));
    let read = host
        .read(&action_id, &action_identifier)
        .await
        .expect("action exists");
    host.update(
        &action_identifier,
        resource(
            "security_control.AutomatedAction",
            "notify",
            &[
                ("name", string("notify")),
                ("execution_condition", string("true")),
                ("is_enabled", boolean(false)),
                (
                    "workflow",
                    block(&[
                        ("service_principal_id", string("100")),
                        ("workflow_id", string("300")),
                    ]),
                ),
            ],
        ),
        &read,
        &["is_enabled", "simple_notification", "workflow"],
    )
    .await;
    let read = host
        .read(&action_id, &action_identifier)
        .await
        .expect("action exists");
    assert!(attribute(&read, "workflow").contains("300"));
    host.delete(&action_id, &action_identifier).await;
    assert!(host.read(&action_id, &action_identifier).await.is_none());

    // Activation delete turns Security Control off.
    host.delete(&id, &identifier).await;
    let read = host
        .read(&id, &identifier)
        .await
        .expect("activation remains");
    assert!(attribute(&read, "is_active").contains("false"));
}
