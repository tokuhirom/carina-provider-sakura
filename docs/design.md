# carina-provider-sakura — design

This document records the design of the SAKURA Cloud provider for
[Carina](https://github.com/carina-rs/carina). The implementation
language is decided in [ADR 0001](adr/0001-implement-in-rust.md).

## Layers

```
CarinaProvider impl (lib.rs)           resource dispatch, Carina protocol
  └─ resource modules (activation.rs)  desired/persisted values <-> API models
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
Configuration follows sacloud-sdk-go (`SAKURA_SERVICE_PRINCIPAL_ID`,
`SAKURA_SERVICE_PRINCIPAL_KEY_KID`, `SAKURA_PRIVATE_KEY` /
`SAKURA_PRIVATE_KEY_PATH`, `SAKURA_TOKEN_ENDPOINT`).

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
analogous to Carina's AWS world: the host reads the service principal settings, performs and
caches the token exchange, and the SDK exposes a registered bearer token
whose `authorize` sets `Authorization: Bearer …`. See ADR 0002 for the
alternative.

## Endpoints

| API              | Default endpoint                                                      | Override variable                   |
| ---------------- | --------------------------------------------------------------------- | ----------------------------------- |
| Security Control | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/securitycontrol/1.0` | `SAKURA_ENDPOINTS_SECURITY_CONTROL` |

The override variable is the one the SAKURA Cloud SDKs and `sakumock env`
use. The component declares `secure.sakura.ad.jp` as its only egress
host. The Carina host also denies loopback destinations, so a component
cannot reach a local sakumock through `carina` itself; the native tests
cover that path instead.

## Resource: `sakura.security_control.Activation`

```crn
sakura.security_control.Activation {
  service_principal_id = "113700000000"
}
```

| Attribute                | Shape  | Notes |
| ------------------------ | ------ | ----- |
| `service_principal_id`   | string | Required. Updatable. |
| `is_active`              | bool   | Optional, default `true`. Updatable. |
| `automated_action_limit` | int    | Provider-populated. |

- The activation is a per-project singleton with no server-assigned ID,
  so the applied identifier is the fixed string `activation`.
- Create sends `POST /activation`. A `409` (already activated) is a
  definite rejection and yields `not_created`; adopt an existing
  activation with an `import` block instead. When the desired
  `is_active` is `false`, create follows the `POST` with a `PUT`.
- Update sends `PUT /activation` with the patched state.
- The API cannot remove an activation, so delete turns Security Control
  off (`PUT` with `isActive: false`). Destruction protection is on by
  default; opting out requires `directives { prevent_destroy = false }`.

## Next resources

- `sakura.security_control.EvaluationRule`: one of the 14 fixed rules
  (`EvaluationRuleID`); the rule ID is the identifier. "Create" adopts the
  rule with `PUT`, delete disables it.
- `sakura.security_control.AutomatedAction`: full CRUD; the
  server-assigned `automatedActionId` is the identifier. `action` is a
  union discriminated by `actionType` (`simpleNotification`,
  `workflows`).

The generated client and its sakumock tests already cover both.
