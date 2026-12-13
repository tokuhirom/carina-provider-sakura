//! The built provider component, loaded by Carina's real plugin host and
//! driven against sakumock.
//!
//! What this covers that the native tests in `carina-provider-sakura/tests/`
//! do not: the `wasm32-wasip2` component itself, the WIT boundary, schema
//! export and admission by the host, the host's request preparation from
//! `carina-core` values, egress policy, and the real wasi:http transport.
//!
//! Authentication runs the production path: the provider block carries an
//! access token (what `carina-sakura` passes), which the component
//! registers with the host and sends as a bearer token. The component under
//! test is built with the test-only `sakumock-e2e` feature, which only
//! moves the endpoints to sakumock (see
//! `carina-provider-sakura/src/transport.rs`). The host
//! reaches sakumock through its integration-test HTTP route, which maps
//! `secure.sakura.ad.jp:18951` to a loopback proxy in front of
//! `sakumock all`, which serves every API under its path prefix
//! (`/security-control`, `/simplemq`, ...). The proxy swaps the dummy
//! bearer token for the HTTP Basic credentials some sakumock services
//! insist on.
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
/// Must match the port of `SAKUMOCK_E2E_ENDPOINT` in the provider. The
/// proxy listens here and sakumock on the next port.
const SAKUMOCK_PORT: u16 = 18951;

// -- Harness ------------------------------------------------------------------

struct Sakumock(Child);

impl Drop for Sakumock {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Start `sakumock all` behind a [`BasicAuthProxy`] and return the
/// address the host's test route should reach.
fn start_sakumock() -> (Sakumock, SocketAddr) {
    let binary = std::env::var_os("SAKUMOCK_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("sakumock"));
    let upstream: SocketAddr = ([127, 0, 0, 1], SAKUMOCK_PORT + 1).into();
    let child = Command::new(binary)
        .args(["all", "--addr", &upstream.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start sakumock (set SAKUMOCK_BIN or put sakumock on PATH)");
    let deadline = Instant::now() + Duration::from_secs(20);
    while TcpStream::connect(upstream).is_err() {
        assert!(
            Instant::now() < deadline,
            "sakumock did not start on {upstream}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let proxy = basic_auth_proxy(upstream);
    (Sakumock(child), proxy)
}

/// A loopback HTTP/1.1 proxy that turns the component's bearer token into
/// HTTP Basic credentials.
///
/// The component sends a bearer token, as a service-principal client
/// does. sakumock's
/// SimpleMQ control plane accepts only HTTP Basic, so requests are
/// rewritten here before they reach it. Each request is forwarded on a
/// fresh upstream connection with `Connection: close`, which keeps the
/// proxy free of HTTP framing beyond the request head and body.
fn basic_auth_proxy(upstream: SocketAddr) -> SocketAddr {
    let listener =
        std::net::TcpListener::bind(("127.0.0.1", SAKUMOCK_PORT)).expect("bind the e2e proxy port");
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let _ = proxy_one(client, upstream);
            });
        }
    });
    addr
}

/// `(method and path, Authorization)` of every request the proxy forwarded.
static SEEN_AUTHORIZATION: std::sync::Mutex<Vec<(String, String)>> =
    std::sync::Mutex::new(Vec::new());

fn proxy_one(mut client: TcpStream, upstream: SocketAddr) -> std::io::Result<()> {
    use std::io::{Read, Write};
    // Read the request head.
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if client.read(&mut byte)? == 0 {
            return Ok(());
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let mut lines: Vec<String> = Vec::new();
    let mut content_length = 0usize;
    let target = head.split(' ').take(2).collect::<Vec<_>>().join(" ");
    let mut authorization = String::new();
    for line in head.split("\r\n").filter(|line| !line.is_empty()) {
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("authorization:") {
            authorization = line["authorization:".len()..].trim().to_string();
            continue;
        }
        if lower.starts_with("connection:") {
            continue;
        }
        if let Some(value) = lower.strip_prefix("content-length:") {
            content_length = value.trim().parse().unwrap_or(0);
        }
        lines.push(line.to_string());
    }
    // `sakumock-access-token:sakumock-access-token-secret`, the dummy
    // credentials `sakumock env` prints.
    lines.push(
        "Authorization: Basic c2FrdW1vY2stYWNjZXNzLXRva2VuOnNha3Vtb2NrLWFjY2Vzcy10b2tlbi1zZWNyZXQ="
            .into(),
    );
    lines.push("Connection: close".into());
    let mut body = vec![0u8; content_length];
    client.read_exact(&mut body)?;
    SEEN_AUTHORIZATION
        .lock()
        .unwrap()
        .push((target, authorization));

    let mut server = TcpStream::connect(upstream)?;
    server.write_all(format!("{}\r\n\r\n", lines.join("\r\n")).as_bytes())?;
    server.write_all(&body)?;
    let mut response = Vec::new();
    server.read_to_end(&mut response)?;
    client.write_all(&response)?;
    client.flush()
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
        // The production credential path: the access token that
        // `carina-sakura` would pass, registered by the component and sent
        // as a bearer token.
        attributes: indexmap::IndexMap::<String, Value>::from_iter([(
            "bearer_token".to_string(),
            string(E2E_TOKEN),
        )])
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

/// The access token the provider block passes in this test.
const E2E_TOKEN: &str = "e2e-access-token";

fn string(value: &str) -> Value {
    Value::Concrete(ConcreteValue::String(value.into()))
}

/// An enum value as the DSL writes it: a bare snake_case identifier.
fn enum_identifier(value: &str) -> Value {
    Value::Concrete(ConcreteValue::EnumIdentifier(
        carina_core::resource::RawEnumIdentifier::parse(value),
    ))
}

/// A value as the DSL's `secret(...)` writes it.
fn secret(value: &str) -> Value {
    Value::Deferred(carina_core::resource::DeferredValue::Secret(
        carina_core::resource::SecretPayload::from_observation(string(value)),
    ))
}

fn int(value: i64) -> Value {
    Value::Concrete(ConcreteValue::Int(value))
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
async fn resources_through_carina_host() {
    let (_sakumock, addr) = start_sakumock();
    let host = load_host(addr).await;

    // The host admitted every exported schema.
    for resource_type in [
        "security_control.Activation",
        "security_control.EvaluationRule",
        "security_control.AutomatedAction",
        "simple_mq.Queue",
        "kms.Key",
        "secret_manager.Vault",
        "secret_manager.Secret",
        "simple_notification.Destination",
        "simple_notification.Group",
        "simple_notification.Routing",
        "eventbus.ProcessConfiguration",
        "eventbus.Schedule",
        "eventbus.Trigger",
        "iam.Project",
        "iam.Folder",
        "iam.Group",
        "iam.GroupMembership",
        "iam.ServicePrincipal",
        "iam.ServicePrincipalKey",
        "iam.Policy",
        "iam.OrganizationIdPolicy",
        "object_storage.Bucket",
        "object_storage.BucketEncryptionConfig",
        "object_storage.BucketReplicationConfig",
        "object_storage.Permission",
        "apigw.Subscription",
        "apigw.Service",
        "apigw.Route",
        "apigw.Group",
        "apigw.User",
        "apigw.Domain",
        "apigw.Cert",
        "monitoring_suite.LogStorage",
        "monitoring_suite.MetricStorage",
        "monitoring_suite.TraceStorage",
        "monitoring_suite.LogRouting",
        "monitoring_suite.MetricRouting",
        "cloudhsm.CloudHSM",
        "cloudhsm.Client",
        "cloudhsm.License",
        "cloudhsm.Peer",
        "addon.Ai",
        "addon.Datalake",
        "addon.Dwh",
        "addon.Etl",
        "addon.Query",
        "addon.Search",
        "addon.Streaming",
        "addon.Cdn",
        "addon.Ddos",
        "addon.Waf",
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

    security_control(&host).await;
    simple_mq_queue(&host).await;
    kms_and_secretmanager(&host).await;
    simple_notification(&host).await;
    eventbus(&host).await;
    iam(&host).await;
    object_storage(&host).await;
    apigw(&host).await;
    monitoring_suite(&host).await;
    networking_suite(&host).await;
    cloudhsm(&host).await;
    addon(&host).await;
    authentication_used_the_provider_block_token();
}

/// Every request carried the provider block's token as a bearer token.
fn authentication_used_the_provider_block_token() {
    let seen = SEEN_AUTHORIZATION.lock().unwrap();
    assert!(!seen.is_empty(), "requests reached the proxy");
    for (target, auth) in seen.iter() {
        assert_eq!(auth, &format!("Bearer {E2E_TOKEN}"), "{target}");
    }
}

async fn security_control(host: &Host) {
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

async fn simple_mq_queue(host: &Host) {
    // Create with non-default settings (POST, then PUT), update, delete.
    let queue = resource(
        "simple_mq.Queue",
        "jobs",
        &[
            ("name", string("jobs-queue")),
            ("description", string("Background jobs")),
            ("tags", strings(&["app"])),
            ("visibility_timeout_seconds", int(60)),
        ],
    );
    let id = queue.id.clone();
    let (identifier, created) = host.create(queue).await;
    assert!(attribute(&created, "queue_id").contains(identifier.as_str()));
    assert!(attribute(&created, "visibility_timeout_seconds").contains("60"));
    // The schema default reached the API.
    assert!(attribute(&created, "expire_seconds").contains("345600"));
    let read = host.read(&id, &identifier).await.expect("queue exists");
    assert!(attribute(&read, "description").contains("Background jobs"));
    host.update(
        &identifier,
        resource(
            "simple_mq.Queue",
            "jobs",
            &[
                ("name", string("jobs-queue")),
                ("tags", strings(&["app", "jobs"])),
                ("visibility_timeout_seconds", int(120)),
                ("expire_seconds", int(86400)),
            ],
        ),
        &read,
        &[
            "description",
            "tags",
            "visibility_timeout_seconds",
            "expire_seconds",
        ],
    )
    .await;
    let read = host.read(&id, &identifier).await.expect("queue exists");
    assert!(attribute(&read, "visibility_timeout_seconds").contains("120"));
    assert!(attribute(&read, "expire_seconds").contains("86400"));
    assert!(attribute(&read, "tags").contains("jobs"));
    assert_eq!(attribute(&read, "description"), "None");
    host.delete(&id, &identifier).await;
    assert!(host.read(&id, &identifier).await.is_none());
}

async fn kms_and_secretmanager(host: &Host) {
    // KMS key: create suspended (POST, then status), update, delete
    // (schedules destruction, after which the key reads as gone).
    let key = resource(
        "kms.Key",
        "app_key",
        &[
            ("name", string("app-key")),
            ("status", enum_identifier("suspended")),
        ],
    );
    let key_id = key.id.clone();
    let (key_identifier, created) = host.create(key).await;
    assert!(attribute(&created, "key_id").contains(key_identifier.as_str()));
    assert!(attribute(&created, "status").contains("suspended"));
    let read = host
        .read(&key_id, &key_identifier)
        .await
        .expect("key exists");
    host.update(
        &key_identifier,
        resource(
            "kms.Key",
            "app_key",
            &[
                ("name", string("app-key")),
                ("description", string("Application data")),
                ("status", enum_identifier("active")),
            ],
        ),
        &read,
        &["description", "status"],
    )
    .await;
    let read = host
        .read(&key_id, &key_identifier)
        .await
        .expect("key exists");
    assert!(attribute(&read, "status").contains("active"));
    assert!(attribute(&read, "description").contains("Application data"));

    // Vault encrypted with the key.
    let vault = resource(
        "secret_manager.Vault",
        "app_secrets",
        &[
            ("name", string("app-secrets")),
            ("kms_key_id", string(key_identifier.as_str())),
            ("tags", strings(&["app"])),
        ],
    );
    let vault_id = vault.id.clone();
    let (vault_identifier, created) = host.create(vault).await;
    assert!(attribute(&created, "kms_key_id").contains(key_identifier.as_str()));
    let read = host
        .read(&vault_id, &vault_identifier)
        .await
        .expect("vault exists");
    host.update(
        &vault_identifier,
        resource(
            "secret_manager.Vault",
            "app_secrets",
            &[
                ("name", string("app-secrets-2")),
                ("kms_key_id", string(key_identifier.as_str())),
            ],
        ),
        &read,
        &["name", "tags"],
    )
    .await;
    let read = host
        .read(&vault_id, &vault_identifier)
        .await
        .expect("vault exists");
    assert!(attribute(&read, "name").contains("app-secrets-2"));
    assert_eq!(attribute(&read, "tags"), "None");
    // Secret in the vault, its value written with secret(...).
    let secret_resource = |value: &str| {
        resource(
            "secret_manager.Secret",
            "db_password",
            &[
                ("vault_id", string(vault_identifier.as_str())),
                ("name", string("db-password")),
                ("value", secret(value)),
            ],
        )
    };
    let secret_id = secret_resource("s3cr3t").id.clone();
    let (secret_identifier, created) = host.create(secret_resource("s3cr3t")).await;
    assert_eq!(
        secret_identifier.as_str(),
        format!("{}/db-password", vault_identifier.as_str())
    );
    assert!(attribute(&created, "latest_version").contains('1'));
    let read = host
        .read(&secret_id, &secret_identifier)
        .await
        .expect("secret exists");
    host.update(
        &secret_identifier,
        secret_resource("n3w"),
        &read,
        &["value"],
    )
    .await;
    let read = host
        .read(&secret_id, &secret_identifier)
        .await
        .expect("secret exists");
    assert!(attribute(&read, "latest_version").contains('2'));
    host.delete(&secret_id, &secret_identifier).await;
    assert!(host.read(&secret_id, &secret_identifier).await.is_none());

    host.delete(&vault_id, &vault_identifier).await;
    assert!(host.read(&vault_id, &vault_identifier).await.is_none());

    host.delete(&key_id, &key_identifier).await;
    assert!(host.read(&key_id, &key_identifier).await.is_none());
}

async fn simple_notification(host: &Host) {
    // Destination -> group -> routing, as a configuration chains them.
    let destination = resource(
        "simple_notification.Destination",
        "ops_mail",
        &[
            ("name", string("ops mail")),
            ("type", enum_identifier("email")),
            ("value", string("ops@example.com")),
        ],
    );
    let destination_id = destination.id.clone();
    let (destination_identifier, created) = host.create(destination).await;
    assert!(attribute(&created, "destination_id").contains(destination_identifier.as_str()));
    assert!(attribute(&created, "type").contains("email"));

    let group_resource = |tags: &[&str]| {
        let mut attributes = vec![
            ("name", string("ops")),
            ("destinations", strings(&[destination_identifier.as_str()])),
        ];
        if !tags.is_empty() {
            attributes.push(("tags", strings(tags)));
        }
        resource("simple_notification.Group", "ops", &attributes)
    };
    let group_id = group_resource(&[]).id.clone();
    let (group_identifier, created) = host.create(group_resource(&[])).await;
    assert!(attribute(&created, "destinations").contains(destination_identifier.as_str()));
    host.update(
        &group_identifier,
        group_resource(&["team"]),
        &created,
        &["tags"],
    )
    .await;
    let read = host
        .read(&group_id, &group_identifier)
        .await
        .expect("group exists");
    assert!(attribute(&read, "tags").contains("team"));

    let routing = resource(
        "simple_notification.Routing",
        "prod_alerts",
        &[
            ("name", string("prod alerts")),
            ("source_id", string("1")),
            ("target_group_id", string(group_identifier.as_str())),
            (
                "match_labels",
                Value::Concrete(ConcreteValue::List(vec![block(&[
                    ("name", string("environment")),
                    ("value", string("production")),
                ])])),
            ),
        ],
    );
    let routing_id = routing.id.clone();
    let (routing_identifier, created) = host.create(routing).await;
    assert!(attribute(&created, "match_labels").contains("production"));
    assert!(attribute(&created, "priority_rank").contains('1'));

    host.delete(&routing_id, &routing_identifier).await;
    assert!(host.read(&routing_id, &routing_identifier).await.is_none());
    host.delete(&group_id, &group_identifier).await;
    assert!(host.read(&group_id, &group_identifier).await.is_none());
    host.delete(&destination_id, &destination_identifier).await;
    assert!(
        host.read(&destination_id, &destination_identifier)
            .await
            .is_none()
    );
}

async fn eventbus(host: &Host) {
    // Process configuration with write-only credentials, then a schedule
    // and a trigger that run it.
    let process = resource(
        "eventbus.ProcessConfiguration",
        "notify",
        &[
            ("name", string("notify ops")),
            ("destination", enum_identifier("simplenotification")),
            (
                "parameters",
                block(&[
                    ("group_id", string("123456789012")),
                    ("message", string("nightly job")),
                ]),
            ),
            ("sakura_access_token", secret("token")),
            ("sakura_access_token_secret", secret("token-secret")),
        ],
    );
    let process_id = process.id.clone();
    let (process_identifier, created) = host.create(process).await;
    assert!(attribute(&created, "process_configuration_id").contains(process_identifier.as_str()));
    assert!(attribute(&created, "parameters").contains("nightly job"));
    assert_eq!(attribute(&created, "sakura_access_token"), "None");

    let schedule_resource = |recurring_step: i64| {
        resource(
            "eventbus.Schedule",
            "nightly",
            &[
                ("name", string("nightly")),
                (
                    "process_configuration_id",
                    string(process_identifier.as_str()),
                ),
                ("starts_at", int(1_700_000_000_000)),
                ("recurring_step", int(recurring_step)),
                ("recurring_unit", enum_identifier("hour")),
            ],
        )
    };
    let schedule_id = schedule_resource(1).id.clone();
    let (schedule_identifier, created) = host.create(schedule_resource(1)).await;
    assert!(attribute(&created, "starts_at").contains("1700000000000"));
    host.update(
        &schedule_identifier,
        schedule_resource(6),
        &created,
        &["recurring_step"],
    )
    .await;
    let read = host
        .read(&schedule_id, &schedule_identifier)
        .await
        .expect("schedule exists");
    assert!(attribute(&read, "recurring_step").contains('6'));

    let trigger = resource(
        "eventbus.Trigger",
        "alerts",
        &[
            ("name", string("alerts")),
            (
                "process_configuration_id",
                string(process_identifier.as_str()),
            ),
            ("source", string("monitoring")),
            (
                "conditions",
                Value::Concrete(ConcreteValue::List(vec![block(&[
                    ("key", string("level")),
                    ("op", enum_identifier("eq")),
                    ("values", strings(&["error"])),
                ])])),
            ),
        ],
    );
    let trigger_id = trigger.id.clone();
    let (trigger_identifier, created) = host.create(trigger).await;
    assert!(attribute(&created, "conditions").contains("error"));

    host.delete(&trigger_id, &trigger_identifier).await;
    assert!(host.read(&trigger_id, &trigger_identifier).await.is_none());
    host.delete(&schedule_id, &schedule_identifier).await;
    assert!(
        host.read(&schedule_id, &schedule_identifier)
            .await
            .is_none()
    );
    host.delete(&process_id, &process_identifier).await;
    assert!(host.read(&process_id, &process_identifier).await.is_none());
}

/// A throwaway RSA public key; sakumock stores keys verbatim.
const IAM_PUBLIC_KEY: &str = "\\
-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA55TLmKrkQEMbUu8Rlyx+
Kw8DcwF6JoRaG+allI7kCpXcUlcmqmqTiPTmvwy4g3mUI2IrKjPj2qmlBXUYuF9E
XGYYNFLNFQh8QbuHshnb/TUmiNuD906P+nqmElv6qVWy4HLyFo858qvoR7NNmKza
aUgqqa1NCMSSGUhHFJNiwUz+81W7QoNO+k1UfSJTFmm69FpCgbyS5dQuSqCbOV+c
AqXr8br3yVUBf9HbFqsXQkTKJ6SfeYpzsbTK46sH3GAO2XfX4gdOqRPV7GAIqH2f
eqCwmfeo7N/qDcZQsPDxs8dkL/LFh6GyyTWbdnwTTFhfVOBKiIu5PofkDKv4D1RI
BQIDAQAB
-----END PUBLIC KEY-----
";

async fn iam(host: &Host) {
    // Folder -> project in it -> service principal -> key, plus a group.
    let folder = resource("iam.Folder", "platform", &[("name", string("platform"))]);
    let folder_id = folder.id.clone();
    let (folder_identifier, created) = host.create(folder).await;
    assert!(attribute(&created, "folder_id").contains(folder_identifier.as_str()));

    let project_resource = |name: &str| {
        resource(
            "iam.Project",
            "app",
            &[
                ("code", string("carina-e2e")),
                ("name", string(name)),
                ("parent_folder_id", string(folder_identifier.as_str())),
            ],
        )
    };
    let project_id = project_resource("app").id.clone();
    let (project_identifier, created) = host.create(project_resource("app")).await;
    assert!(attribute(&created, "parent_folder_id").contains(folder_identifier.as_str()));
    host.update(
        &project_identifier,
        project_resource("application"),
        &created,
        &["name"],
    )
    .await;
    let read = host
        .read(&project_id, &project_identifier)
        .await
        .expect("project exists");
    assert!(attribute(&read, "name").contains("application"));

    let group = resource("iam.Group", "ops", &[("name", string("ops"))]);
    let group_id = group.id.clone();
    let (group_identifier, _) = host.create(group).await;
    let membership = resource(
        "iam.GroupMembership",
        "ops",
        &[
            ("group_id", string(group_identifier.as_str())),
            ("compat_user_ids", strings(&["111100000001"])),
        ],
    );
    let membership_id = membership.id.clone();
    let (membership_identifier, created) = host.create(membership).await;
    assert!(attribute(&created, "compat_user_ids").contains("111100000001"));
    host.delete(&membership_id, &membership_identifier).await;
    assert!(
        host.read(&membership_id, &membership_identifier)
            .await
            .is_none()
    );

    let service_principal = resource(
        "iam.ServicePrincipal",
        "deployer",
        &[
            ("name", string("deployer")),
            ("project_id", string(project_identifier.as_str())),
        ],
    );
    let service_principal_id = service_principal.id.clone();
    let (service_principal_identifier, _) = host.create(service_principal).await;

    let key_resource = |enabled: bool| {
        resource(
            "iam.ServicePrincipalKey",
            "deployer",
            &[
                (
                    "service_principal_id",
                    string(service_principal_identifier.as_str()),
                ),
                ("public_key", string(IAM_PUBLIC_KEY)),
                ("enabled", boolean(enabled)),
            ],
        )
    };
    let key_id = key_resource(true).id.clone();
    let (key_identifier, created) = host.create(key_resource(true)).await;
    assert!(
        key_identifier
            .as_str()
            .starts_with(&format!("{}/", service_principal_identifier.as_str()))
    );
    assert!(attribute(&created, "kid").starts_with("Some"));
    host.update(&key_identifier, key_resource(false), &created, &["enabled"])
        .await;
    let read = host
        .read(&key_id, &key_identifier)
        .await
        .expect("key exists");
    assert!(attribute(&read, "enabled").contains("false"));

    // The project's IAM policy grants the group and the service principal.
    let principal =
        |kind: &str, id: &str| block(&[("type", enum_identifier(kind)), ("id", string(id))]);
    let policy_resource = |role: &str| {
        resource(
            "iam.Policy",
            "app",
            &[
                ("target", enum_identifier("project")),
                ("target_id", string(project_identifier.as_str())),
                (
                    "bindings",
                    Value::Concrete(ConcreteValue::List(vec![block(&[
                        ("role", string(role)),
                        (
                            "principals",
                            Value::Concrete(ConcreteValue::List(vec![
                                principal("group", group_identifier.as_str()),
                                principal(
                                    "service_principal",
                                    service_principal_identifier.as_str(),
                                ),
                            ])),
                        ),
                    ])])),
                ),
            ],
        )
    };
    let policy_id = policy_resource("viewer").id.clone();
    let (policy_identifier, created) = host.create(policy_resource("viewer")).await;
    assert_eq!(
        policy_identifier.as_str(),
        format!("project/{}", project_identifier.as_str())
    );
    assert!(attribute(&created, "bindings").contains("service_principal"));
    host.update(
        &policy_identifier,
        policy_resource("editor"),
        &created,
        &["bindings"],
    )
    .await;
    let read = host
        .read(&policy_id, &policy_identifier)
        .await
        .expect("policy exists");
    assert!(attribute(&read, "bindings").contains("editor"));
    host.delete(&policy_id, &policy_identifier).await;
    let read = host
        .read(&policy_id, &policy_identifier)
        .await
        .expect("the policy outlives the resource");
    assert!(!attribute(&read, "bindings").contains("editor"));

    let id_policy = resource(
        "iam.OrganizationIdPolicy",
        "organization",
        &[(
            "bindings",
            Value::Concrete(ConcreteValue::List(vec![block(&[
                ("role", string("member")),
                (
                    "principals",
                    Value::Concrete(ConcreteValue::List(vec![principal(
                        "group",
                        group_identifier.as_str(),
                    )])),
                ),
            ])])),
        )],
    );
    let id_policy_id = id_policy.id.clone();
    let (id_policy_identifier, created) = host.create(id_policy).await;
    assert_eq!(id_policy_identifier.as_str(), "organization");
    assert!(attribute(&created, "bindings").contains("member"));
    host.delete(&id_policy_id, &id_policy_identifier).await;

    host.delete(&key_id, &key_identifier).await;
    assert!(host.read(&key_id, &key_identifier).await.is_none());
    host.delete(&service_principal_id, &service_principal_identifier)
        .await;
    assert!(
        host.read(&service_principal_id, &service_principal_identifier)
            .await
            .is_none()
    );
    host.delete(&group_id, &group_identifier).await;
    assert!(host.read(&group_id, &group_identifier).await.is_none());
    host.delete(&project_id, &project_identifier).await;
    assert!(host.read(&project_id, &project_identifier).await.is_none());
    host.delete(&folder_id, &folder_identifier).await;
    assert!(host.read(&folder_id, &folder_identifier).await.is_none());
}

async fn object_storage(host: &Host) {
    // Two buckets in different sites, encryption and replication on the
    // first, and a permission for it.
    let source = resource(
        "object_storage.Bucket",
        "data",
        &[
            ("site_id", string("isk01")),
            ("name", string("carina-e2e-data")),
        ],
    );
    let source_id = source.id.clone();
    let (source_identifier, created) = host.create(source).await;
    assert_eq!(source_identifier.as_str(), "isk01/carina-e2e-data");
    assert!(attribute(&created, "plan").contains("standard"));

    let replica = resource(
        "object_storage.Bucket",
        "replica",
        &[
            ("site_id", string("tky01")),
            ("name", string("carina-e2e-replica")),
        ],
    );
    let replica_id = replica.id.clone();
    let (replica_identifier, _) = host.create(replica).await;

    let encryption_resource = |key: &str| {
        resource(
            "object_storage.BucketEncryptionConfig",
            "data",
            &[
                ("site_id", string("isk01")),
                ("bucket_name", string("carina-e2e-data")),
                ("kms_key_id", string(key)),
            ],
        )
    };
    let encryption_id = encryption_resource("110000000001").id.clone();
    let (encryption_identifier, created) = host.create(encryption_resource("110000000001")).await;
    host.update(
        &encryption_identifier,
        encryption_resource("110000000002"),
        &created,
        &["kms_key_id"],
    )
    .await;
    let read = host
        .read(&encryption_id, &encryption_identifier)
        .await
        .expect("encryption exists");
    assert!(attribute(&read, "kms_key_id").contains("110000000002"));

    let replication = resource(
        "object_storage.BucketReplicationConfig",
        "data",
        &[
            ("site_id", string("isk01")),
            ("bucket_name", string("carina-e2e-data")),
            ("dest_bucket", string("carina-e2e-replica")),
        ],
    );
    let replication_id = replication.id.clone();
    let (replication_identifier, created) = host.create(replication).await;
    assert!(attribute(&created, "dest_site_id").contains("tky01"));

    let permission_resource = |write: bool| {
        resource(
            "object_storage.Permission",
            "ci",
            &[
                ("site_id", string("isk01")),
                ("display_name", string("ci")),
                (
                    "bucket_controls",
                    Value::Concrete(ConcreteValue::List(vec![block(&[
                        ("bucket_name", string("carina-e2e-data")),
                        ("can_read", boolean(true)),
                        ("can_write", boolean(write)),
                    ])])),
                ),
            ],
        )
    };
    let permission_id = permission_resource(false).id.clone();
    let (permission_identifier, created) = host.create(permission_resource(false)).await;
    host.update(
        &permission_identifier,
        permission_resource(true),
        &created,
        &["bucket_controls"],
    )
    .await;
    let read = host
        .read(&permission_id, &permission_identifier)
        .await
        .expect("permission exists");
    assert!(attribute(&read, "bucket_controls").contains("can_write"));

    for (id, identifier) in [
        (&permission_id, &permission_identifier),
        (&replication_id, &replication_identifier),
        (&encryption_id, &encryption_identifier),
        (&replica_id, &replica_identifier),
        (&source_id, &source_identifier),
    ] {
        host.delete(id, identifier).await;
        assert!(host.read(id, identifier).await.is_none());
    }
}

async fn monitoring_suite(host: &Host) {
    // A log storage (schema defaults applied by the provider: the host test
    // path does not fill them) and a routing into it, a metric storage and
    // a trace storage.
    let logs = resource(
        "monitoring_suite.LogStorage",
        "app",
        &[("name", string("app-logs")), ("expire_day", int(90))],
    );
    let logs_id = logs.id.clone();
    let (logs_identifier, created) = host.create(logs).await;
    assert!(attribute(&created, "expire_day").contains("90"));
    let routing = resource(
        "monitoring_suite.LogRouting",
        "app",
        &[
            ("log_storage_id", string(logs_identifier.as_str())),
            ("publisher_code", string("appliance")),
            ("variant", string("logs")),
        ],
    );
    let routing_id = routing.id.clone();
    let (routing_identifier, created) = host.create(routing).await;
    assert!(attribute(&created, "log_storage_id").contains(logs_identifier.as_str()));
    let metrics = resource(
        "monitoring_suite.MetricStorage",
        "app",
        &[("name", string("app-metrics"))],
    );
    let metrics_id = metrics.id.clone();
    let (metrics_identifier, _) = host.create(metrics).await;
    let traces = resource(
        "monitoring_suite.TraceStorage",
        "app",
        &[("name", string("app-traces"))],
    );
    let traces_id = traces.id.clone();
    let (traces_identifier, created) = host.create(traces).await;
    assert!(attribute(&created, "ingester_address").contains("Some"));

    // An alert project with a rule on the metric storage, a log measure
    // rule, a notification target and a routing to it.
    let project = resource(
        "monitoring_suite.AlertProject",
        "app",
        &[("name", string("app-alerts"))],
    );
    let project_id = project.id.clone();
    let (project_identifier, _) = host.create(project).await;
    let project_ref = string(project_identifier.as_str());
    let in_project = |extra: &[(&'static str, Value)]| -> Vec<(&'static str, Value)> {
        let mut attributes = vec![("project_id", project_ref.clone())];
        attributes.extend(extra.iter().cloned());
        attributes
    };
    let rule = resource(
        "monitoring_suite.AlertRule",
        "cpu",
        &in_project(&[
            ("metrics_storage_id", string(metrics_identifier.as_str())),
            ("query", string("avg(cpu_usage)")),
            ("enabled_critical", boolean(true)),
            ("threshold_critical", string(">90")),
        ]),
    );
    let rule_id = rule.id.clone();
    let (rule_identifier, created) = host.create(rule).await;
    assert!(attribute(&created, "threshold_critical").contains(">90"));
    let measure = resource(
        "monitoring_suite.AlertLogMeasureRule",
        "errors",
        &in_project(&[
            ("log_storage_id", string(logs_identifier.as_str())),
            ("metrics_storage_id", string(metrics_identifier.as_str())),
            (
                "matchers",
                Value::Concrete(ConcreteValue::List(vec![block(&[
                    ("type", string("string")),
                    ("field", string("log_name")),
                    ("operator", string("like")),
                    ("value", string("%error%")),
                    ("value_list", strings(&[])),
                ])])),
            ),
        ]),
    );
    let measure_id = measure.id.clone();
    let (measure_identifier, created) = host.create(measure).await;
    assert!(attribute(&created, "matchers").contains("%error%"));
    let target = resource(
        "monitoring_suite.AlertNotificationTarget",
        "notice",
        &in_project(&[
            ("service_type", string("SAKURA_SIMPLE_NOTICE")),
            ("url", string("https://example.com/hook")),
        ]),
    );
    let target_id = target.id.clone();
    let (target_identifier, created) = host.create(target).await;
    let target_uid = target_identifier
        .as_str()
        .rsplit('/')
        .next()
        .unwrap()
        .to_string();
    assert!(attribute(&created, "notification_target_id").contains(&target_uid));
    let alert_routing = resource(
        "monitoring_suite.AlertNotificationRouting",
        "all",
        &in_project(&[
            ("notification_target_id", string(&target_uid)),
            ("match_labels", Value::Concrete(ConcreteValue::List(vec![]))),
        ]),
    );
    let alert_routing_id = alert_routing.id.clone();
    let (alert_routing_identifier, created) = host.create(alert_routing).await;
    assert!(attribute(&created, "order").contains('1'));

    let dashboard = resource(
        "monitoring_suite.Dashboard",
        "app",
        &[("name", string("app-overview"))],
    );
    let dashboard_id = dashboard.id.clone();
    let (dashboard_identifier, created) = host.create(dashboard).await;
    assert!(attribute(&created, "dashboard_id").contains(dashboard_identifier.as_str()));

    for (id, identifier) in [
        (&dashboard_id, &dashboard_identifier),
        (&alert_routing_id, &alert_routing_identifier),
        (&target_id, &target_identifier),
        (&measure_id, &measure_identifier),
        (&rule_id, &rule_identifier),
        (&project_id, &project_identifier),
        (&routing_id, &routing_identifier),
        (&logs_id, &logs_identifier),
        (&metrics_id, &metrics_identifier),
        (&traces_id, &traces_identifier),
    ] {
        host.delete(id, identifier).await;
        assert!(host.read(id, identifier).await.is_none());
    }
}

async fn networking_suite(host: &Host) {
    // A subnet group, a subnet and an address picked by the API.
    let group = resource(
        "networking_suite.SubnetGroup",
        "main",
        &[
            ("name", string("main")),
            ("ipv4_address_range_cidr", string("10.0.0.0/16")),
            ("region", string("is1")),
        ],
    );
    let group_id = group.id.clone();
    let (group_identifier, created) = host.create(group).await;
    let srn = |state: &State| match state.attributes.get("srn") {
        Some(Value::Concrete(ConcreteValue::String(srn))) => srn.expose_plaintext().to_string(),
        other => panic!("srn: {other:?}"),
    };
    let group_srn = srn(&created);
    assert!(group_srn.ends_with(&format!(":{}", group_identifier.as_str())));
    let subnet = resource(
        "networking_suite.Subnet",
        "app",
        &[
            ("name", string("app")),
            ("subnet_group_srn", string(&group_srn)),
            ("ipv4_address_range_cidr", string("10.0.1.0/24")),
            ("zone", string("is1c")),
        ],
    );
    let subnet_id = subnet.id.clone();
    let (subnet_identifier, created) = host.create(subnet).await;
    let address = resource(
        "networking_suite.Address",
        "gateway",
        &[("subnet_srn", string(&srn(&created)))],
    );
    let address_id = address.id.clone();
    let (address_identifier, created) = host.create(address).await;
    assert!(attribute(&created, "ip_address").contains("10.0.1."));

    for (id, identifier) in [
        (&address_id, &address_identifier),
        (&subnet_id, &subnet_identifier),
        (&group_id, &group_identifier),
    ] {
        host.delete(id, identifier).await;
        assert!(host.read(id, identifier).await.is_none());
    }
}

async fn cloudhsm(host: &Host) {
    // A CloudHSM with a client certificate and a peer, and a license.
    let hsm = resource(
        "cloudhsm.CloudHSM",
        "main",
        &[
            ("name", string("carina-e2e")),
            ("ipv4_network_address", string("192.168.100.0")),
            ("ipv4_prefix_length", int(24)),
        ],
    );
    let hsm_id = hsm.id.clone();
    let (hsm_identifier, created) = host.create(hsm).await;
    assert!(attribute(&created, "cloudhsm_id").contains(hsm_identifier.as_str()));
    let client = resource(
        "cloudhsm.Client",
        "app",
        &[
            ("cloudhsm_id", string(hsm_identifier.as_str())),
            ("name", string("app")),
            (
                "certificate",
                string(include_str!(
                    "../../carina-provider-sakura/tests/fixtures/apigw/rsa.crt"
                )),
            ),
        ],
    );
    let client_id = client.id.clone();
    let (client_identifier, created) = host.create(client).await;
    assert!(attribute(&created, "client_id").contains("Some"));
    let peer = resource(
        "cloudhsm.Peer",
        "office",
        &[
            ("cloudhsm_id", string(hsm_identifier.as_str())),
            ("router_id", string("113700000999")),
            ("secret_key", secret("PAIRINGSECRETKEY")),
        ],
    );
    let peer_id = peer.id.clone();
    let (peer_identifier, created) = host.create(peer).await;
    assert!(attribute(&created, "router_id").contains("113700000999"));
    let license = resource(
        "cloudhsm.License",
        "main",
        &[
            ("name", string("carina-e2e")),
            ("service_class", string("cloud/cloudhsm/license/l7")),
        ],
    );
    let license_id = license.id.clone();
    let (license_identifier, _) = host.create(license).await;

    for (id, identifier) in [
        (&peer_id, &peer_identifier),
        (&client_id, &client_identifier),
        (&hsm_id, &hsm_identifier),
        (&license_id, &license_identifier),
    ] {
        host.delete(id, identifier).await;
        assert!(host.read(id, identifier).await.is_none());
    }
}

async fn addon(host: &Host) {
    // A search service and a streaming service; sakumock finishes the
    // deployments at once (the provider fills the location default, which
    // the host test path does not apply).
    let search = resource(
        "addon.Search",
        "main",
        &[
            ("location", string("japaneast")),
            ("sku", int(2)),
            ("replica_count", int(1)),
            ("partition_count", int(1)),
        ],
    );
    let search_id = search.id.clone();
    let (search_identifier, created) = host.create(search).await;
    assert!(search_identifier.as_str().contains('/'));
    assert!(attribute(&created, "replica_count").contains('1'));
    let streaming = resource("addon.Streaming", "main", &[("unit_count", string("10"))]);
    let streaming_id = streaming.id.clone();
    let (streaming_identifier, created) = host.create(streaming).await;
    assert!(attribute(&created, "unit_count").contains("10"));

    let cdn = resource(
        "addon.Cdn",
        "main",
        &[
            ("location", string("japaneast")),
            ("pricing_level", int(1)),
            ("patterns", strings(&["/*"])),
            (
                "origin",
                block(&[
                    ("host_name", string("origin.example.com")),
                    ("host_header", string("www.example.com")),
                ]),
            ),
        ],
    );
    let cdn_id = cdn.id.clone();
    let (cdn_identifier, created) = host.create(cdn).await;
    assert!(attribute(&created, "origin").contains("origin.example.com"));

    for (id, identifier) in [
        (&search_id, &search_identifier),
        (&streaming_id, &streaming_identifier),
        (&cdn_id, &cdn_identifier),
    ] {
        host.delete(id, identifier).await;
        assert!(host.read(id, identifier).await.is_none());
    }
}

async fn apigw(host: &Host) {
    // A subscription to sakumock's trial plan, a service and a route.
    let subscription = resource(
        "apigw.Subscription",
        "main",
        &[
            ("name", string("carina-e2e")),
            ("plan_id", string("5878785c-2f94-5539-80af-e293470d6435")),
        ],
    );
    let subscription_id = subscription.id.clone();
    let (subscription_identifier, _) = host.create(subscription).await;

    let service_resource = |host_name: &str| {
        resource(
            "apigw.Service",
            "backend",
            &[
                ("subscription_id", string(subscription_identifier.as_str())),
                ("name", string("backend")),
                ("protocol", string("https")),
                ("host", string(host_name)),
                ("port", int(443)),
            ],
        )
    };
    let service_id = service_resource("backend.example.com").id.clone();
    let (service_identifier, created) = host.create(service_resource("backend.example.com")).await;
    assert!(attribute(&created, "retries").contains('5'));
    host.update(
        &service_identifier,
        service_resource("api.example.com"),
        &created,
        &["host"],
    )
    .await;
    let read = host
        .read(&service_id, &service_identifier)
        .await
        .expect("service exists");
    assert!(attribute(&read, "host").contains("api.example.com"));

    let route = resource(
        "apigw.Route",
        "api",
        &[
            ("service_id", string(service_identifier.as_str())),
            ("name", string("api")),
            ("path", string("/api")),
            ("methods", strings(&["GET"])),
            (
                "request_transformation",
                block(&[("remove", block(&[("header_keys", strings(&["X-Debug"]))]))]),
            ),
        ],
    );
    let route_id = route.id.clone();
    let (route_identifier, created) = host.create(route).await;
    assert!(attribute(&created, "methods").contains("GET"));
    assert!(attribute(&created, "request_transformation").contains("X-Debug"));

    // A group, a user in it with Basic credentials, and a route only the
    // group may call. The password goes through secret(...) and is never
    // read back.
    let group = resource("apigw.Group", "readers", &[("name", string("readers"))]);
    let group_id = group.id.clone();
    let (group_identifier, _) = host.create(group).await;
    let user = resource(
        "apigw.User",
        "alice",
        &[
            ("name", string("alice")),
            ("group_ids", strings(&[group_identifier.as_str()])),
            (
                "authentication",
                block(&[(
                    "basic_auth",
                    block(&[("username", string("alice")), ("password", secret("pw"))]),
                )]),
            ),
        ],
    );
    let user_id = user.id.clone();
    let (user_identifier, created) = host.create(user).await;
    assert!(attribute(&created, "group_ids").contains(group_identifier.as_str()));
    assert!(attribute(&created, "authentication").contains("alice"));
    assert!(!attribute(&created, "authentication").contains("pw\""));
    let private = resource(
        "apigw.Route",
        "private",
        &[
            ("service_id", string(service_identifier.as_str())),
            ("name", string("private")),
            ("path", string("/private")),
            (
                "authorized_group_ids",
                strings(&[group_identifier.as_str()]),
            ),
        ],
    );
    let private_id = private.id.clone();
    let (private_identifier, created) = host.create(private).await;
    assert!(attribute(&created, "authorized_group_ids").contains(group_identifier.as_str()));

    // A certificate whose PEM material goes through secret(...), and a
    // custom domain that serves it.
    let cert = resource(
        "apigw.Cert",
        "api",
        &[
            ("name", string("api-cert")),
            (
                "rsa",
                block(&[
                    (
                        "cert",
                        secret(include_str!(
                            "../../carina-provider-sakura/tests/fixtures/apigw/rsa.crt"
                        )),
                    ),
                    (
                        "key",
                        secret(include_str!(
                            "../../carina-provider-sakura/tests/fixtures/apigw/rsa.key"
                        )),
                    ),
                ]),
            ),
        ],
    );
    let cert_id = cert.id.clone();
    let (cert_identifier, created) = host.create(cert).await;
    assert!(!attribute(&created, "rsa").contains("BEGIN"));
    assert!(attribute(&created, "rsa_expired_at").contains("T"));
    let domain = resource(
        "apigw.Domain",
        "api",
        &[
            ("domain_name", string("api.example.com")),
            ("certificate_id", string(cert_identifier.as_str())),
        ],
    );
    let domain_id = domain.id.clone();
    let (domain_identifier, created) = host.create(domain).await;
    assert!(attribute(&created, "certificate_name").contains("api-cert"));

    // OIDC settings (the client secret is write-only) and a service that
    // authenticates with them.
    let oidc = resource(
        "apigw.Oidc",
        "idp",
        &[
            ("name", string("idp")),
            ("authentication_methods", strings(&["accessToken"])),
            ("issuer", string("https://login.example.com")),
            ("client_id", string("carina-e2e")),
            ("client_secret", secret("e2e-client-secret")),
        ],
    );
    let oidc_id = oidc.id.clone();
    let (oidc_identifier, created) = host.create(oidc).await;
    assert!(!attribute(&created, "client_secret").contains("e2e-client-secret"));
    // A subscription serves one service.
    let internal_plan = resource(
        "apigw.Subscription",
        "internal",
        &[
            ("name", string("carina-e2e-internal")),
            ("plan_id", string("5878785c-2f94-5539-80af-e293470d6435")),
        ],
    );
    let internal_plan_id = internal_plan.id.clone();
    let (internal_plan_identifier, _) = host.create(internal_plan).await;
    let internal = resource(
        "apigw.Service",
        "internal",
        &[
            ("subscription_id", string(internal_plan_identifier.as_str())),
            ("name", string("internal")),
            ("protocol", string("https")),
            ("host", string("internal.example.com")),
            ("port", int(443)),
            ("authentication", string("oidc")),
            ("oidc_id", string(oidc_identifier.as_str())),
        ],
    );
    let internal_id = internal.id.clone();
    let (internal_identifier, created) = host.create(internal).await;
    assert!(attribute(&created, "oidc_id").contains(oidc_identifier.as_str()));

    for (id, identifier) in [
        (&internal_id, &internal_identifier),
        (&internal_plan_id, &internal_plan_identifier),
        (&oidc_id, &oidc_identifier),
        (&domain_id, &domain_identifier),
        (&cert_id, &cert_identifier),
        (&private_id, &private_identifier),
        (&user_id, &user_identifier),
        (&group_id, &group_identifier),
        (&route_id, &route_identifier),
        (&service_id, &service_identifier),
        (&subscription_id, &subscription_identifier),
    ] {
        host.delete(id, identifier).await;
        assert!(host.read(id, identifier).await.is_none());
    }
}
