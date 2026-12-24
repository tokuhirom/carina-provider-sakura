# carina-provider-sakura — design

This document records the design of the SAKURA Cloud provider for
[Carina](https://github.com/carina-rs/carina). The implementation
language is decided in [ADR 0001](adr/0001-implement-in-rust.md).

## Layers

```
CarinaProvider impl (lib.rs)           resource dispatch, Carina protocol
  └─ resource modules (activation.rs,  desired/persisted values <-> API models
     evaluation_rule.rs, …; attrs.rs)
       └─ API clients (generated/*.rs, generated from openapi/ by xtask;
          runtime in openapi_runtime.rs)
            builds *unsigned* http::Request, decodes responses
            └─ Transport (transport.rs)
                 signs (Authorization) and sends
```

- **API clients** know URLs, JSON shapes and error bodies. They never see
  credentials. They are generated from the vendored portal specs in
  `openapi/` ([ADR 0003](adr/0003-generate-api-clients-in-repo.md));
  regenerate with `mise run codegen`.
- **Transport** is the only place that touches credentials. In the
  Carina host it is `HostTransport` (`BearerTokenTransport` over the
  SDK's wasi:http); tests use a transport that signs with sakumock's dummy
  credentials and sends with a native HTTP client.
- **Resource modules** map between Carina values and API models and pick
  the correct create verdict (`not_created`, `succeeded`, or an
  identifier-reported failure when the outcome is unknown).

## Credentials

The provider authenticates with service principal keys only
([ADR 0002](adr/0002-service-principal-keys-only.md)): a JWT signed with
the service principal's RSA private key is exchanged for a temporary
access token (RFC 7523), which is sent as `Authorization: Bearer …`.

Who does what is decided in
[ADR 0007](adr/0007-credentials-through-provider-block.md) and
[ADR 0008](adr/0008-wrapper-in-go.md):

```
SAKURA_* variables / SAKURA profile
  └─ carina-sakura (Go, cmd/carina-sakura)  sacloud-sdk-go loads the key,
       │                                    signs and exchanges it, and
       │                                    sets SAKURA_BEARER_TOKEN;
       │                                    then execs carina
       └─ carina CLI                        reads SAKURA_BEARER_TOKEN, the
            │                               declared default of bearer_token
            └─ component: initialize(attrs)
                 └─ BearerTokenTransport (transport.rs)
                      registers the token with the host once,
                      sends every request with it; 401 -> "run
                      carina-sakura again"
```

- `BearerTokenTransport<S: BearerSender>` owns the token. `BearerSender`
  is the seam to the SDK: in the component it registers the value with
  the host (which redacts it from diagnostics) and sends over wasi:http.
  Native tests plug in a plain HTTP client.
- The component never sees the private key and cannot refresh the
  token; a run that outlives the token fails with a clear message.
- `bearer_token` is declared as a secret attribute, so Carina keeps it out
  of plans and diagnostics. A saved plan can only be applied with the token
  it was made with; `carina-sakura` reuses a token until it expires only
  when a SAKURA profile is in use
  ([ADR 0014](adr/0014-bearer-token-is-a-secret-attribute.md)).
- `main.rs` declares `SAKURA_BEARER_TOKEN` as the default variable of
  `bearer_token`, so users can omit the attribute
  ([ADR 0015](adr/0015-default-variable-for-bearer-token.md)).

Configuration follows SAKURA Cloud's shared conventions
([sacloud-conventions.md](sacloud-conventions.md)), implemented by
sacloud-sdk-go in the wrapper. Host-resolved credentials
([ADR 0006](adr/0006-credentials-from-sakura-profiles.md)) remain the
preferred long-term shape and are kept as a proposal for the maintainer
to relay.

## Endpoints

| API              | Default endpoint                                                      | Override variable                   |
| ---------------- | --------------------------------------------------------------------- | ----------------------------------- |
| Security Control | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/securitycontrol/1.0` | `SAKURA_ENDPOINTS_SECURITY_CONTROL` |
| SimpleMQ queues  | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1`           | `SAKURA_ENDPOINTS_SIMPLE_MQ_QUEUE`  |
| KMS              | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1`           | `SAKURA_ENDPOINTS_KMS`              |
| Secret Manager   | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1`           | `SAKURA_ENDPOINTS_SECRETMANAGER`    |
| Simple Notification | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1`        | `SAKURA_ENDPOINTS_SIMPLE_NOTIFICATION` |
| EventBus         | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1`           | `SAKURA_ENDPOINTS_EVENTBUS`         |
| IAM              | `https://secure.sakura.ad.jp/cloud/api/iam/1.0`                       | `SAKURA_ENDPOINTS_IAM`              |
| Object Storage   | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/objectstorage/1.0` (+ `/fed/v1` or `/<site>/v2`) | `SAKURA_ENDPOINTS_OBJECT_STORAGE` |
| API Gateway      | `https://secure.sakura.ad.jp/cloud/api/apigw/1.0` | `SAKURA_ENDPOINTS_APIGW` |
| Monitoring Suite | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/monitoring/1.0` | `SAKURA_ENDPOINTS_MONITORING_SUITE` |
| CloudHSM | `https://secure.sakura.ad.jp/cloud/zone/is1b/api/cloud/1.1` | `SAKURA_ENDPOINTS_CLOUDHSM` |
| Networking Suite | `https://secure.sakura.ad.jp/cloud/zone/is1c/api/cloud/1.1` | `SAKURA_ENDPOINTS_NETWORKING_SUITE` |
| Add-on | `https://secure.sakura.ad.jp/cloud/api/addon/1.0` | `SAKURA_ENDPOINTS_ADDON` |

KMS and Secret Manager use `tk1a`, the endpoint sacloud-sdk-go and the
Terraform provider use, rather than the first server of their specs
(`is1a`), so that keys and vaults are the ones those tools see. CloudHSM
uses `is1b`, the default zone of sacloud-sdk-go's CloudHSM client; other
zones are not supported yet.

The override variable is the one the SAKURA Cloud SDKs and `sakumock env`
use. It only works in native tests: the Carina host gives third-party
components no environment variables (`SHARED_ENV_ALLOWLIST` in
`carina-plugin-host/src/wasm_factory.rs` is `HOME` and `RUST_LOG`), so
under `carina` the provider always uses the default endpoint.
Credentials come through the provider block instead (see above). The component declares `secure.sakura.ad.jp` as its only egress
host. The Carina host also denies loopback destinations, so a component
cannot reach a local sakumock through `carina` itself. The native tests
cover the provider logic, and the end-to-end tests in [e2e/](../e2e/README.md)
load the component into Carina's host library, whose integration-test
route can reach sakumock.

## Resources

User-facing reference pages live in [registry/](registry/index.md) in the
Carina docs bundle layout. How to add a resource is described in
[adding-a-resource.md](adding-a-resource.md). The design points of the
current resources:

- `sakura.security_control.Activation` (`activation.rs`): a per-project
  singleton with no server-assigned ID, so the identifier is the fixed
  string `activation`. A `409` on create is a definite rejection
  (`not_created`); adopt an existing activation with `import`. The API
  cannot remove an activation, so delete sets `isActive: false`, and
  destruction is prevented by default.
- `sakura.security_control.EvaluationRule` (`evaluation_rule.rs`): one of
  the 14 server-defined rules. The rule ID is a create-only enum and the
  identifier. Create and update both `PUT` the whole configuration;
  delete disables the rule and keeps its parameters. The rule decides
  which parameters are allowed (zones, object storage sites, only a
  service principal, or nothing); the module validates that before any
  request. Empty and missing zone/site lists both mean "all", so only
  non-empty lists are observed.
- `sakura.security_control.AutomatedAction` (`automated_action.rs`):
  ordinary CRUD with the server-assigned `automatedActionId` as the
  identifier. The `ActionDefinition` union is exposed as two exclusive
  blocks, `simple_notification` and `workflow`, enforced by an
  `ExactlyOne` field group. The API has no idempotency key, so a create
  with an unknown outcome lists actions and adopts the single exact
  match; otherwise it reports `not_created` with a message naming the
  action to check for.
