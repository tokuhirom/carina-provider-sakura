# ADR 0006: Read credentials from SAKURA Cloud profiles

- Status: Superseded in part by [ADR 0007](0007-credentials-through-provider-block.md): credentials now come through the provider block, and the `carina-sakura` wrapper reads the profile. The source order below still holds; host resolution remains a long-term proposal.
- Date: 2026-12-13
- Amends: [ADR 0002](0002-service-principal-keys-only.md)

## Context

[ADR 0002](0002-service-principal-keys-only.md) settled on service
principal keys, configured through the `SAKURA_*` environment variables
of sacloud-sdk-go, and left SAKURA Cloud profiles out of scope.

SAKURA Cloud tools share configuration through **profiles**, specified in
[sacloud/guide `profile/`](https://github.com/sacloud/guide/tree/main/profile)
(profile v1). usacloud / `skr`, terraform-provider-sakura and
sacloud-sdk-go (`common/saclient/profile.go`, `parameter.go`) read them.
The points that matter here:

- **Location.** `<dir>/<name>/config.yaml`. `<dir>` is the first of
  `SAKURA_PROFILE_DIR`, `$XDG_CONFIG_HOME/sakura`, `~/.config/sakura`; the
  Go SDK also accepts `SAKURACLOUD_PROFILE_DIR`, `USACLOUD_PROFILE_DIR` and
  the v0 directory `~/.usacloud` for compatibility.
- **Selection.** `<dir>/current` names the current profile; the default
  name is `default`. In sacloud-sdk-go a command-line flag wins, then
  `SAKURA_PROFILE`, then the Terraform provider's `profile` attribute,
  then `current`.
- **Credentials.** The `credentials` section holds either an API key
  (`access_token`, `access_token_secret`) or a service principal key
  (`service_principal_id`, `service_principal_key_kid`, `private_key` or
  `private_key_path`). When both are present, the service principal key
  wins; `private_key` wins over `private_key_path`.
- **Endpoints.** The `endpoints` section overrides per-service API URLs
  (`security_control`, `iam`, ...), intended for sakumock and test
  environments.
- **Precedence.** Tools may have stronger sources. For Terraform:
  configuration file, then environment variables, then the profile, then
  the provider default.
- Profile v0 (`config.json`, `ServicePrincipalID`, `PrivateKeyPEMPath`,
  ...) is still what most tools read today; the guide warns that v1
  support is not yet widespread.

So a user who already uses usacloud or Terraform has their service
principal key in a profile, and expects every SAKURA Cloud tool to find
it there. Asking them to export four environment variables for Carina
alone would be worse than every other tool.

Two Carina facts constrain where a profile can be read:

- A third-party component gets no environment variables except `HOME`
  and `RUST_LOG` (`SHARED_ENV_ALLOWLIST` in
  `carina-plugin-host/src/wasm_factory.rs`), so it cannot see
  `SAKURA_PROFILE`, `SAKURA_PROFILE_DIR` or the `SAKURA_*` credentials.
- A private key or token read by the component would bypass the host's
  redaction unless registered as protected material, which the SDK only
  offers for AWS sessions and GitHub tokens.

## Decision

Credentials come from the same sources, in the same order, as other
SAKURA Cloud tools:

1. `SAKURA_*` environment variables (ADR 0002's table), as in Terraform.
2. The selected profile's `credentials` section: profile v1, falling back
   to v0 the way sacloud-sdk-go does.

The profile is selected by `SAKURA_PROFILE`, then by an optional
non-secret `profile` attribute on the `provider sakura` block, then by
`current`, then `default`, matching sacloud-sdk-go. Secrets are never
provider block attributes.

Only service principal keys are used (ADR 0002). A profile that holds
only an API key is an error that tells the user to create a service
principal key; it is never sent as Basic auth.

The **Carina host** resolves these sources, not the component: it reads
the environment and the profile, signs the JWT, exchanges it for a bearer
token, caches and refreshes it, and registers it as protected material.
This is the host-resolved credential proposal of ADR 0002, now with a
concrete, documented configuration format: the host implements one
published spec (sacloud/guide profile v1) rather than a provider-defined
scheme, much as Carina's AWS world reads `~/.aws/config`.

The profile's `endpoints` section is non-secret configuration. Once the
host can hand provider configuration to a component, the provider should
honour `endpoints.security_control` (and later services) below an
explicit provider block value, which makes pointing Carina at sakumock a
profile switch. That also needs the egress override described in
[feedback/carina.md](../feedback/carina.md).

## Consequences

- The upstream proposal in [design.md](../design.md) and
  [feedback/carina.md](../feedback/carina.md) now asks for SAKURA profile
  support in the host-resolved credential source, with the source order
  above.
- The provider block gains at most one attribute for this, `profile`.
  Adding it is deferred until the host can act on it, so that the schema
  does not advertise a setting that does nothing.
- Users configure Carina the way they configure usacloud and Terraform.
  Documentation tells them so ([registry/index.md](../registry/index.md)).
- If Carina rejects host-resolved credentials, the fallback in ADR 0002
  (exchange inside the component) would also need the host to grant the
  component the profile directory and the `SAKURA_*` variables, which is
  a further upstream change. Host resolution remains the preferred shape.
- Nothing changes in the code today: `HostTransport` still refuses every
  request.
