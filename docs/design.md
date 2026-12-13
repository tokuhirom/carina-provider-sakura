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
  Carina host it is `HostTransport`; tests use a transport that signs
  with sakumock's dummy credentials and sends with a native HTTP client.
- **Resource modules** map between Carina values and API models and pick
  the correct create verdict (`not_created`, `succeeded`, or an
  identifier-reported failure when the outcome is unknown).

## Credentials (blocked upstream)

The provider authenticates with service principal keys only
([ADR 0002](adr/0002-service-principal-keys-only.md)): a JWT signed with
the service principal's RSA private key is exchanged for a temporary
bearer token (RFC 7523), which is sent as `Authorization: Bearer …`.
Configuration follows SAKURA Cloud's shared conventions
([sacloud-conventions.md](sacloud-conventions.md)): the `SAKURA_*`
variables of sacloud-sdk-go (`SAKURA_SERVICE_PRINCIPAL_ID`,
`SAKURA_SERVICE_PRINCIPAL_KEY_KID`, `SAKURA_PRIVATE_KEY` /
`SAKURA_PRIVATE_KEY_PATH`, `SAKURA_TOKEN_ENDPOINT`), then the selected
SAKURA Cloud profile's `credentials` section
([ADR 0006](adr/0006-credentials-from-sakura-profiles.md)).

Carina's plugin SDK only transmits requests through `RegisteredRequest`,
which only the SDK can mint from credential material registered with the
host for redaction. At the pinned revision the material variants are
`aws-session` and `github-token`. There is no SAKURA Cloud variant, and
sending unregistered secrets would bypass the host's redaction of errors
and diagnostics.

Until Carina supports SAKURA Cloud credentials, `HostTransport` refuses
every request with a clear error, and the provider is exercised only
through native tests against sakumock. The upstream change this project
would ask Carina for (relayed by the maintainer; this repository does not
file anything upstream itself) is host-resolved SAKURA Cloud credentials,
analogous to Carina's AWS world: the host reads the service principal
settings from the environment and the SAKURA Cloud profile (as the AWS
world reads `~/.aws/config`), performs and caches the token exchange, and the SDK exposes a registered bearer token
whose `authorize` sets `Authorization: Bearer …`. See ADR 0002 for the
alternative.

## Endpoints

| API              | Default endpoint                                                      | Override variable                   |
| ---------------- | --------------------------------------------------------------------- | ----------------------------------- |
| Security Control | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/securitycontrol/1.0` | `SAKURA_ENDPOINTS_SECURITY_CONTROL` |
| SimpleMQ queues  | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1`           | `SAKURA_ENDPOINTS_SIMPLE_MQ_QUEUE`  |
| KMS              | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1`           | `SAKURA_ENDPOINTS_KMS`              |
| Secret Manager   | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1`           | `SAKURA_ENDPOINTS_SECRETMANAGER`    |
| Simple Notification | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1`        | `SAKURA_ENDPOINTS_SIMPLE_NOTIFICATION` |
| EventBus         | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1`           | `SAKURA_ENDPOINTS_EVENTBUS`         |

KMS and Secret Manager use `tk1a`, the endpoint sacloud-sdk-go and the
Terraform provider use, rather than the first server of their specs
(`is1a`), so that keys and vaults are the ones those tools see.

The override variable is the one the SAKURA Cloud SDKs and `sakumock env`
use. It only works in native tests: the Carina host gives third-party
components no environment variables (`SHARED_ENV_ALLOWLIST` in
`carina-plugin-host/src/wasm_factory.rs` is `HOME` and `RUST_LOG`), so
under `carina` the provider always uses the default endpoint. The
same applies to the service principal settings above, which is one
more reason credentials have to be resolved by the host. The component declares `secure.sakura.ad.jp` as its only egress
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
