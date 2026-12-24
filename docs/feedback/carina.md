# Feedback for Carina: building a third-party provider

> **Note:** This feedback was drafted by AI (Claude) from observations made while building this provider. It may contain mistakes or guesses.

Observed while building this provider, using
`carina-rs/carina-provider-github` as the template. Entries are dated
(JST). Those dated 2026-12-13 and 2026-12-19 were observed with Carina
v0.18.0 (`carina-rs/carina` at `eabef884e1930c70041b9140c5ea9a7d3346fde0`,
provider protocol 28). The provider moved to v0.22.0
(`e5a04e76499e9d14018baec70cb7fe1d366f81c4`, protocol 30) on 2026-12-24;
entries that v0.22.0 resolves say so in an **Update** note. Entries
without a note were not all re-checked.

## What worked well

- **A small, current template exists.** `carina-provider-github` is a
  single-resource HTTP provider with native fake-API tests, CI and pinned
  toolchain. Copying its layout got a buildable component quickly.
- **The SDK owns the WIT.** `carina_plugin_sdk::export_provider!(T, http,
  egress: [...])` is the whole guest boundary; no `wit-bindgen` setup.
- **Typed create outcomes.** `CreateAttempt` → `not_created` / `issued(..)
  .succeeded` / `identifier_reported(observation, error)` forces the
  provider to say whether a failed request may have created something. This
  maps cleanly onto "4xx proves rejection, anything else is uncertain".
- **Schemas are validated when built.** `ResourceSchema::...validate()`
  plus `expect_diagnostic` catches schema mistakes at startup and in unit
  tests.
- **Provider logic is testable natively.** `dispatch_create`, `read`,
  `update` and `delete` can be called directly from `cargo test`, so the
  whole lifecycle runs against a local mock (sakumock) without the CLI.
- **Explicit egress.** Declaring the hosts a component may reach is easy
  and reviewable.

## What was hard

### Saved plans and short-lived credentials (2026-12-24)

Since protocol 29 a saved plan stores an Argon2id hash of each secret
provider attribute, and `carina apply <plan>` refuses the plan when the
current value differs (`site/src/content/reference/cli/apply.md`, "Secret
provider configuration"; checked with the v0.22.0 CLI: `saved plan provider
sakura: secret attribute bearer_token changed since the plan was created;
run carina plan again`).

- **Problem:** the check treats a changed credential as a changed
  configuration. Short-lived credentials change by design. With a SAKURA
  profile on one machine, `carina-sakura` reuses a cached access token
  until it expires, so `plan --out` and `apply` work as separate commands
  within that time. With a key from environment variables only, it gets a
  new token on every run. AWS session tokens obtained per CI job, which
  Carina's sandbox guide recommends, should behave the same way (not
  tested).
- **Impact:** `plan --out` in one CI job and `apply` in a later one, the
  usual reviewed-plan flow, cannot work with such credentials unless the
  same token is carried between the jobs, which is what hiding it from the
  plan was meant to avoid. Locally, a plan reviewed for longer than the
  token lives must be made again.
- **Proposal:** let a provider declare that a secret attribute is a
  credential whose value may change between plan and apply (for example a
  flag on `secret_attribute`), and compare only the variable name for it.
  The provider can still check that both runs act on the same account.

### Components built with Rust 1.100 cannot be loaded (2026-12-24)

- **Problem:** the `wasm32-wasip2` standard library of Rust 1.100.1 imports
  the WASI interfaces at 0.2.12, including `exit-with-code` of
  `wasi:cli/exit`. Carina v0.22.0 refuses such a component: `component
  imports instance wasi:cli/exit@0.2.12, but a matching implementation was
  not found in the linker`, caused by `instance export exit-with-code has
  the wrong type`.
- **Cause:** not the 0.2.x version difference. wasmtime 43, which Carina
  uses, implements `exit-with-code` but links it only when the
  `cli-exit-with-code` option is on, and `carina-plugin-host/src/wasm_factory.rs`
  passes `cli::exit::LinkOptions::default()`, which leaves it off. The
  same code is on `main` at `f31bb5e`.
- **Impact:** every provider is held at Rust 1.99.x. This provider's
  update to 1.100.1 (#81) is blocked by it.
- **Proposal:** turn the option on:

  ```rust
  let mut exit_opts = cli::exit::LinkOptions::default();
  exit_opts.cli_exit_with_code(true);
  ```

  We checked this on v0.22.0: with only that change, this provider built
  with Rust 1.100.1 passes `e2e/tests/carina_host.rs` (every resource
  created, read, updated and deleted against sakumock).

### Lock format 5 needs an intermediate Carina release (2026-12-24)

Carina v0.22.0 rejects `carina-providers.lock` format 5, which v0.18.0
writes, and asks the user to run `init` with v0.21.0 first. The message is
clear, but anyone upgrading by more than one release has to install an
extra Carina version. Converting the previous format for a few more
releases would make upgrades a single step.

### Credentials: no way for a third party to add a credential kind (2026-12-13)

> **Update (2026-12-24, v0.22.0).** Largely resolved. `SecretMaterial` is
> generic, with `authorize_bearer` and `authorize_header`, and
> `export_provider!` accepts `credentials:` with default variable names.
> Host-side token exchange and refresh (idea 1) remain open.

> **Update (2026-12-13).** Carina's author pointed out that a provider can
> take a token from provider block attributes today, and
> `GithubTokenMaterial` accepts any bearer value. The provider now takes
> an access token that way, obtained by the `carina-sakura` wrapper
> (`docs/adr/0007-credentials-through-provider-block.md`); the
> remaining problems are listed in the next entry. The original entry
> follows, since a named generic bearer kind and host-resolved
> credentials would still be better.

The SDK only transmits requests through `RegisteredRequest`, which only the
SDK can construct, from credential material registered with the host for
redaction. The material set is closed:

- `carina-plugin-wit/wit/diagnostics.wit`: `variant material {
  aws-session(aws-session), github-token(string) }`
- `carina-provider-protocol/src/diagnostics.rs`: `enum ProtectedMaterial`
- `carina-plugin-sdk/src/protected_material.rs`: only
  `RegisteredGithubToken::authorize` (sets `Bearer`) and the AWS session

A provider for any other cloud cannot send an authenticated request at all
without changing Carina's WIT, protocol and SDK. SAKURA Cloud needs either
a bearer token obtained by an RFC 7523 JWT exchange (service principal
keys) or HTTP Basic. Ideas, in order of preference:

1. Host-resolved credentials per provider kind, like the AWS world (the
   host performs the exchange and caches/refreshes the token). For SAKURA
   Cloud the host would read the standard sources every SAKURA tool uses:
   `SAKURA_*` environment variables, then the profile file
   (`~/.config/sakura/<name>/config.yaml`, spec in
   <https://github.com/sacloud/guide/blob/main/profile/README.md>),
   the same way the AWS world reads `~/.aws/config`. The component cannot
   do this itself: it only receives `HOME` and `RUST_LOG`, has no
   preopened directories, and must never hold the private key anyway
   (see `docs/adr/0006-credentials-from-sakura-profiles.md`).
2. A generic registered "bearer token" and "basic credentials" material,
   so providers can register what they obtain.
3. Documentation saying that new credential kinds require an upstream
   change, so authors know before starting.

### Credentials through the provider block: remaining rough edges (2026-12-13)

> **Update (2026-12-24, v0.22.0).** Resolved: provider block values in
> plain text (`secret_attribute`; the provider now uses it, see
> `docs/adr/0014-bearer-token-is-a-secret-attribute.md`), the material named
> after GitHub (`SecretMaterial`), and requests without `Authorization`
> (`wasi_http::send_unregistered`). `validate` no longer needs the
> variable, but `plan` still fails when a named variable is unset. Refresh
> during a run and access to the user's tool configuration remain open.

Found while implementing ADR 0007 at `eabef88`. The provider now takes a
SAKURA Cloud access token in the provider block
(`bearer_token = env('SAKURA_BEARER_TOKEN')`), obtained by a Go wrapper,
`carina-sakura`, that runs `carina`.

- **Provider block values are in plain text in `carina plan --json`** (and,
  per Carina's author, in saved plans). We checked with a private key in
  an earlier version: the whole PEM appeared in the JSON plan. The text
  `carina plan` output does not show it. Carina's author plans to protect
  these values; until then the provider's docs warn users. Moving the key
  exchange into the wrapper limits the exposure to a short-lived token.
- **`secret()` is rejected in provider configuration**:
  `[secret-position] secret() and decrypt() cannot be used in provider or
  backend configuration`. So a user cannot mark the token as secret
  themselves. A schema-level "sensitive" flag on
  `provider_config_attribute_types` (or allowing `secret()` there) would
  let the host redact it.
- **An unset `env()` variable fails `carina plan`** (`env(): environment
  variable 'SAKURA_PRIVATE_KEY' is not set`), even when the plan has no
  state and needs no credentials. An optional form (for example
  `env('X', '')` with a default) would let `validate`/`plan` work in CI
  without secrets.
- **The bearer material is named after GitHub.** Any provider that gets a
  bearer token must register it as `GithubTokenMaterial`. A neutral name
  (`BearerTokenMaterial`) would make the intended use clear; the behaviour
  (redaction plus `Authorization: Bearer`) is already generic.
- **No way to send a request without `Authorization`.** `send_request`
  takes only a `RegisteredRequest`, minted only by authorizing with
  registered material. A component cannot perform an OAuth token request
  (RFC 7523 here) without sending some bearer header with it. This is one
  reason the exchange moved into the wrapper. An SDK entry point for
  unauthenticated requests (still egress-checked) would allow providers to
  exchange and refresh tokens themselves.
- **No refresh during a run.** The component only has the token the
  wrapper obtained, so an `apply` that outlives it fails with `401`. A host
  hook for provider-specific credential resolution (idea 1 above) would
  fix this and make the wrapper unnecessary.
- **The component cannot read the user's tool configuration.** SAKURA
  Cloud tools share a profile file (`~/.config/sakura/<name>/config.yaml`)
  and `private_key_path`; the component gets no files and only `HOME` /
  `RUST_LOG`. Hence the wrapper.

### Local emulators cannot be reached through the CLI (2026-12-13)

`carina-plugin-host/src/wasm_factory.rs` (`check_host`,
`vet_resolved_destination`) denies loopback, private and IP-literal
destinations, and the egress list is fixed at compile time by
`export_provider!`. The only bypass is `with_http_test_route`, behind the
`test-utils` feature, plain HTTP only. So `carina plan` cannot be pointed at
sakumock / LocalStack-style emulators for manual end-to-end testing. A
documented developer override (for example, a CLI flag that maps a declared
egress host to a loopback address for trusted local providers) would help.

### Endpoint overrides vs. static egress (2026-12-13)

Cloud SDKs commonly allow endpoint overrides (here
`SAKURA_ENDPOINTS_SECURITY_CONTROL`). With a compile-time egress list, an
override to another host is always denied. It is unclear whether this is
intended; guidance would help.

### Provider-author guide gaps (2026-12-13, revised)

The provider-writing guide under `site/src/content/providers/writing/`
(getting started, schemas, implementing operations, testing, docs bundle,
publishing) covers far more than first assumed; an earlier version of this
entry said there was no guide, which was wrong. It is not linked from the
repository README or `docs/protocol.md`, which is where we looked first, so
a pointer there would help. Questions that still needed source reading:

- How to model a **singleton resource with no server-assigned ID** (here the
  per-project Security Control activation). `AppliedIdentifier` must be
  non-empty; we used a fixed string.
- How to model a resource the API **cannot delete** (activation can only be
  turned off; evaluation rules are a fixed set that can only be
  configured). Is "delete = reset to default" the expected pattern?
- When `normalize_desired` is needed versus schema defaults.
- Which `ProviderError` kind maps to which CLI behaviour (for example,
  whether `not_found` on read is treated as absent).

### Unknown-outcome creates without an identifier (2026-12-13)

When a create request may have reached the cloud but the response is lost,
and the cloud assigns the identifier (SAKURA Cloud automated actions), the
synchronous verdicts are `not_created` (claims nothing exists) or
`issued(identifier, ...)` (needs the identifier we do not have).
`CreateAttempt::preserve` can express "in flight, no identifier yet", but
only with a `PhasedToken`, which forces a provider with no async
operations to implement the poll/resume machinery. A simple "outcome
unknown, no identifier" verdict, or a documented pattern for it, would
avoid providers choosing between a false `not_created` and a lot of
plumbing. We list and adopt an exact match, otherwise report
`not_created` with a message.

### Enum values that are not identifiers (2026-12-13, revised)

SAKURA Cloud enum values are kebab-case (`server-no-public-ip`). The SDK
refuses a closed enum with `DslTransform::HyphenToUnderscore`
(`carina-plugin-sdk/src/lib.rs`,
`schema_admission_rejects_a_closed_enum_transform_before_guest_serialization`),
so we declare the raw values. Checked with `carina validate` and
`carina plan` built from the pinned revision:

- A quoted string (`evaluation_rule_id = 'server-no-public-ip'`) is
  rejected: "expects an enum identifier, got a string literal". Our first
  docs and example assumed it worked.
- A bare identifier with underscores (`server_no_public_ip`, or
  `EvaluationRuleId.server_no_public_ip`) is accepted, and the plan shows
  and sends `server-no-public-ip`. This works without declaring
  `dsl_aliases`, which is not documented anywhere we could find.
- The error message lists the hyphenated spellings
  (`sakura.security_control.EvaluationRule.EvaluationRuleId.server-no-public-ip`),
  which do not parse (`-` becomes subtraction).
- The fully qualified form with underscores, which the error message
  presents as valid
  (`sakura.security_control.EvaluationRule.EvaluationRuleId.server_no_public_ip`),
  fails with "Undefined identifier `sakura`" for this third-party
  provider. The `types-and-values` reference only shows `aws.` and
  `awscc.` namespaces.

A sentence in the schema guide on how API values with hyphens are
spelled in `.crn`, and error messages that list only spellings that
work, would have saved a broken example.

### Third-party providers get no environment variables (2026-12-13)

> **Update (2026-12-24, v0.22.0).** Documented: the new "Provider Sandbox"
> guide says every provider sees only `HOME` and `RUST_LOG`, and the
> first-party allowlists are gone.

`build_sandboxed_wasi_ctx_for_store` in
`carina-plugin-host/src/wasm_factory.rs` gives an untrusted (third-party)
component only `SHARED_ENV_ALLOWLIST` (`HOME`, `RUST_LOG`); the AWS and
GitHub providers get their own allowlists. So a provider cannot honour
SDK-standard configuration variables such as
`SAKURA_ENDPOINTS_SECURITY_CONTROL` or the service principal settings,
and nothing tells the author: `std::env::var` simply returns nothing.
The provider-writing guide could say so, and point to provider block
attributes as the supported way to configure a provider.

### End-to-end testing a third-party component (2026-12-13)

To check that the built component works in Carina (not just as native
Rust), `e2e/tests/carina_host.rs` loads it with `carina-plugin-host` and
drives create/read/update/delete against sakumock. That works, but only
by copying glue from `carina-plugin-host/tests/wasm_integration_test.rs`:
`VerifiedLoad::for_test`, a hand-written `carina-providers.lock` for
egress consent, `prepare_provider_ready_config`, `ProviderPreparationContext::for_test`,
`create_permit_with_schemas_for_test`, `update_permit_with_schemas_for_test`,
`delete_permit_for_test` and `with_http_test_route`, several of them
`#[doc(hidden)]`. Each Carina upgrade may break this. Two things would
make it a supported workflow:

1. A small public test harness ("load this component, give it this
   config and route, run these `.crn` files through plan/apply") in
   `carina-plugin-host` or the SDK.
2. A CLI-level escape hatch for trusted local providers, such as
   mapping a declared egress host to a loopback address, so
   `carina apply` itself can run against an emulator (see "Local
   emulators cannot be reached through the CLI" above).

`carina validate` and `carina plan` with no state need no credentials,
which made checking every documentation snippet with the real CLI easy
(`e2e/tests/docs_examples.rs`); that check found that our first
EvaluationRule docs used a spelling Carina rejects.

### API discoverability papercuts (2026-12-13)

- Two `Value` types: protocol `types::Value` for attributes, but
  `AttributeSchema::with_default` takes `carina_core::resource::Value`
  (`Value::Concrete(ConcreteValue::Bool(true))`).
- `Retryability` lives in `carina_core::provider_text`, not in
  `carina_plugin_sdk::types` next to `ProviderError`.
- `ValidatedResourceSchema` exposes the resource type only through
  `as_schema()`.
- `Debug` of a create verdict renders messages as `<provider text>` in
  native tests, so asserting on an error message needs the
  `test_utils::provider_text` binding machinery.

### Upgrade cadence (2026-12-13)

> **Update (2026-12-24, v0.22.0).** The "Versioning and Compatibility" page
> now has a table of releases and protocol versions, which answered which
> Carina releases can load a build. The minimum still equals the current
> version (30), so the point below stands: from v0.18.0 to v0.22.0 the
> protocol changed twice in 11 days.

The minimum supported provider protocol equals the current one (28), so
every protocol bump requires every provider to rebuild against a new SDK
revision. The SDK is consumed by git `rev` (not crates.io) and brings in
`carina-core`. That is workable for first-party providers released in
lockstep, but a stated compatibility policy (how long a protocol stays
supported) would help third parties plan.

### Releasing and installing a third-party provider (2026-12-13)

Observed while setting up `release.yml` on
`carina-rs/provider-release@23f693069e0481ce3d49a6d55d1a0658ea113917` and
loading the result with the `carina` v0.18.0 release binary.

- **A second toolchain file.** provider-release reads only
  `.github/wasm-toolchain` and ignores `rust-toolchain.toml`, so the Rust
  version lives in one more place (we also have `mise.toml`). We added a
  consistency check. Reading `rust-toolchain.toml`'s `channel` when it is
  an exact version would remove the duplicate.
- **`docs-bundle.py` is copy-and-adapt.** The caller contract says to copy
  carina-provider-aws's script, which assumes generated
  `generated-docs/<provider>/<service>/<name>.md` pages with YAML
  frontmatter. A provider with hand-written pages already in bundle layout
  has to write its own packager. A packager inside provider-release (or
  `carina-docs-bundle build <dir>`) would help.
- **No way to smoke-test the GitHub source before a release exists.** The
  `github.com/...` resolver only talks to `api.github.com`, so the
  install path can only be exercised after a real release. We test the
  identical optimized component through `file://` first, then the
  release itself in a post-release job.
- **Egress consent keys for `file://` sources are relativized.** With
  `source = 'file:///tmp/rel/x.wasm'` run from `/tmp/work`, `carina init`
  asks for `--accept-egress file://../rel/x.wasm`; the absolute spelling
  from the configuration is not accepted. `carina plan` then reports "no
  consented egress record" with a hint to run `carina init`, which looks
  like it already succeeded.
- **The resolver ignores the system trust store.** Behind a TLS-inspecting
  proxy, `carina init` fails with `invalid peer certificate:
  UnknownIssuer` even when `SSL_CERT_FILE` points at the proxy CA. Corporate
  networks will hit this.
- **Unusable enum spellings give misleading errors.** For the kebab-case
  enum above: a quoted `'server-no-public-ip'` is rejected with "expects an
  enum identifier", `EvaluationRuleId.server-no-public-ip` is parsed as
  integer subtraction ("right operand must be Int"), and
  `EvaluationRuleId.server_no_public_ip` reports "Undefined identifier
  `sakura`". None of them points at the schema.

### provider-release cannot release to a repository with Immutable Releases (2026-12-19)

Observed with `carina-rs/provider-release@23f693069e0481ce3d49a6d55d1a0658ea113917`.

- **`github-release` publishes on creation.** `github-release/action.yml`
  calls `softprops/action-gh-release` without `draft`, so the release is
  public as soon as the component and docs bundle are attached. With
  GitHub's Immutable Releases enabled, nothing can be attached after
  that, so a provider that ships more than those two assets (we also ship
  the `carina-sakura` wrapper archives) cannot use the action. We create
  the release ourselves instead (`docs/adr/0013-immutable-releases.md`).
- **Proposal:** a `draft` input (or a separate `publish-release` step)
  so a caller can attach its own assets to the draft and publish once.
  With Immutable Releases the existing "never replace a tag's assets"
  check also becomes something GitHub enforces for published releases,
  which may simplify `scripts/release-assets.sh`.

### Server-generated secrets end up in state as plain text (2026-12-13)

Some SAKURA Cloud APIs create a secret on the server and return it once:
`PUT /commonserviceitem/{id}/simplemq/rotate-apikey` returns a SimpleMQ
queue's API key. Carina protects only values the *user* writes with
`secret()` (stored as an Argon2id hash); provider-populated attributes
cannot be `write_only` (`site/.../providers/writing/schemas.md`, "Write-only
values") and are stored in plain text
(`site/.../guides/state-management.md`, "State contains the following"),
and the GitHub backend keeps every state version in Git history. So
`sakura.simple_mq.Queue` does not manage the key; users run
`skr simplemq-api rotate-api-key` instead. A sensitive provider-populated
mode, kept out of state or encrypted and readable only through an
explicit output, would let providers manage these keys.

### Delete gets no attributes (2026-12-13)

`DeleteRequest` carries only `directives`
(`carina-provider-protocol/src/types.rs`), not the resource's state. A
delete that takes options can therefore not be configured per resource.
SAKURA Cloud KMS deletes a key by scheduling its destruction after 7 to
90 days; the Terraform provider exposes that as an attribute, but
`sakura.kms.Key` always uses 7 days. Passing the persisted state (or the
desired attributes of the deleted resource) to delete would allow it.

### No way to read a file into a value (2026-12-13)

The built-in functions
(`site/src/content/reference/dsl/built-in-functions.md`) have `env` but
nothing like Terraform's `file()`. `sakura.apigw.Cert` takes a PEM
certificate chain and private key; users must either paste the PEM into
the `.crn` file as a multi-line string or export it into an environment
variable first (`APIGW_TLS_KEY="$(cat key.pem)" carina-sakura apply`),
which is awkward for multi-line values. A `file(path)` function, usable
inside `secret(...)`, would cover certificates, keys and policy
documents.

### Minor (2026-12-13)

- `carina-provider-github` README still says it "requires Carina protocol
  25 (`carina:provider@0.2.0`)" while it pins the v0.18.0 SDK (protocol 28).
