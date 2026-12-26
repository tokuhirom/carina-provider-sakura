# Feedback for Carina: building a third-party provider

> **Note:** This feedback was drafted by AI (Claude) from observations made while building this provider. It may contain mistakes or guesses.

Every entry was re-checked on 2026-12-26 (JST) against Carina v0.23.0
(`cf873aabbf5873b8d4802ab0124c5d881e326565`, also `main` that day) and
`carina-rs/provider-release@23f693069e0481ce3d49a6d55d1a0658ea113917`,
its latest commit. "CLI" means the released v0.23.0 binary; other checks
were made by reading the source and docs. The date in a heading is when we
first hit the problem.

The open entries come first, most important first. Entries that Carina has
since resolved, and those we withdrew, are listed at the end.

## Blocks us now

### Components built with Rust 1.100 cannot be loaded (2026-12-24)

- **Problem:** the `wasm32-wasip2` standard library of Rust 1.100.1 imports
  `exit-with-code` of `wasi:cli/exit`. Carina refuses such a component:
  `component imports instance wasi:cli/exit@0.2.12, but a matching
  implementation was not found in the linker`, caused by `instance export
  exit-with-code has the wrong type`.
- **Cause:** wasmtime 43, which Carina uses, implements `exit-with-code`
  but links it only when the `cli-exit-with-code` option is on.
  `carina-plugin-host/src/wasm_factory.rs` passes
  `cli::exit::LinkOptions::default()`, which leaves it off. The 0.2.x
  version difference is not the cause.
- **Impact:** a provider cannot move past Rust 1.99.x. This provider's
  update to 1.100.1 (#81) is blocked by it.
- **Proposal:** turn the option on:

  ```rust
  let mut exit_opts = cli::exit::LinkOptions::default();
  exit_opts.cli_exit_with_code(true);
  ```

- **Checked:** the v0.23.0 CLI refuses this provider built with Rust 1.100.1.
  On v0.22.0, whose code here is the same, with only the change above
  such a build passes `e2e/tests/carina_host.rs` (resources created, read,
  updated and deleted against sakumock). We did not repeat that on
  v0.23.0.

## Design questions

### Saved plans and short-lived credentials (2026-12-24)

A saved plan stores an Argon2id hash of each secret provider attribute, and
`carina apply <plan>` refuses the plan when the current value differs
(`site/src/content/reference/cli/apply.md`, "Secret provider
configuration"). The CLI says: `saved plan provider sakura: secret
attribute bearer_token changed since the plan was created; run carina plan
again`.

- **Problem:** the check treats a changed credential as a changed
  configuration, but short-lived credentials change by design.
- **Impact:** running `plan --out` in one CI job and `apply` in a later one,
  the usual reviewed-plan flow, fails when each job obtains its own token.
  Our `carina-sakura` wrapper does so when the key comes from environment
  variables. We expect the same for AWS session tokens obtained through OIDC
  in each job, which the Provider Sandbox guide recommends, because the
  apply reference makes no exception for them; we did not test that.
- **Proposal:** let a provider declare that a secret attribute is a
  credential whose value may change between plan and apply (for example a
  flag on `secret_attribute`), and compare only the variable name for it.
- **Trade-off:** the hash also stops a plan from being applied with another
  account's credential. A provider that sets the flag would have to check
  the account itself, as `allowed_account_ids` does for AWS.
- **Alternative on our side:** take the long-lived private key as the secret
  attribute and exchange it inside the component. The key does not change
  between runs, but the provider would then hold it.

### Unknown-outcome creates without an identifier (2026-12-13)

- **Problem:** a create request may have reached the cloud although its
  response was lost, and the cloud assigns the identifier. Carina's state
  has a row for exactly this, `create_outcome_unknown`, but a provider
  cannot ask for it. In `create-verdict`
  (`carina-plugin-wit/wit/types.wit`), `not-created` and `no-resource` claim
  that nothing exists, `identifier-reported` needs the identifier, and
  `in-flight` needs a token to resume from.
- **What the guide covers:** "Implementing operations" resolves this by
  retrying with the same client token. The SAKURA Cloud API for automated
  actions has no client token, so a retry could create a second one.
- **Impact:** we look for an exact match and adopt it. When that fails too,
  we return `not_created` with a message telling the user to look for a
  stray resource, and the next apply may create a duplicate.
- **Proposal:** a verdict such as `outcome_unknown(error)` that keeps the
  `create_outcome_unknown` row. The user then recovers with `import` or
  `carina state forget`, as documented.

### Server-generated secrets end up in state as plain text (2026-12-13)

- **Problem:** some SAKURA Cloud APIs create a secret on the server and
  return it once. For example, `PUT
  /commonserviceitem/{id}/simplemq/rotate-apikey` returns a SimpleMQ queue's
  API key. A provider-populated attribute cannot be `write_only`
  (`site/src/content/providers/writing/schemas.md`), and state stores
  provider-populated values in plain text
  (`site/src/content/guides/state-management.md`). The GitHub backend also
  keeps every earlier state version.
- **Impact:** `sakura.simple_mq.Queue` does not manage the key. Users run
  `skr simplemq-api rotate-api-key` instead.
- **Proposal:** a sensitive mode for provider-populated attributes that
  keeps the value out of state, or encrypts it, and makes it readable only
  through an explicit output.

### Delete gets no attributes (2026-12-13)

- **Problem:** `delete-request` carries only `directives`
  (`carina-plugin-wit/wit/types.wit`), not the resource's state, so an
  option of the delete call cannot be set per resource.
- **Impact:** SAKURA Cloud KMS destroys a key 7 to 90 days after the
  request, and the Terraform provider exposes that period as an attribute.
  `sakura.kms.Key` always uses 7 days.
- **Proposal:** pass the resource's last persisted attributes to delete.

### No way to read a file into a value (2026-12-13)

- **Problem:** the built-in functions
  (`site/src/content/reference/dsl/built-in-functions.md`) have `env` but
  nothing like Terraform's `file()`.
- **Impact:** `sakura.apigw.Cert` takes a PEM certificate chain and private
  key. Users must paste the PEM into the `.crn` file or export it first
  (`APIGW_TLS_KEY="$(cat key.pem)" carina-sakura apply`).
- **Proposal:** a `file(path)` function that can be used inside
  `secret(...)`. It would also help with policy documents.

## Testing a provider

### Local emulators cannot be reached through the CLI (2026-12-13)

- **Problem:** Carina refuses loopback and private addresses and plain HTTP
  for every provider. The Provider Sandbox guide and "Writing a Provider"
  document this as deliberate, "with no exception and no setting", so we do
  not ask to relax it for normal use. It does mean that `carina apply`
  cannot run against an emulator such as sakumock or LocalStack, and the
  testing guide's acceptance tests need the real API.
- **Proposal:** a separate development build or test command, never the
  released `carina`, that maps a declared egress host to a loopback address.
  The test harness in the next entry would serve us as well.

### End-to-end testing a third-party component (2026-12-13)

- **Problem:** to check the built component inside Carina, not just as
  native Rust, `e2e/tests/carina_host.rs` loads it with `carina-plugin-host`
  and drives create, read, update and delete against sakumock. It relies on
  internals meant for Carina's own tests: `VerifiedLoad::for_test`,
  `ProviderPreparationContext::for_test`, the
  `*_permit_with_schemas_for_test` functions, `with_http_test_route` and a
  hand-written `carina-providers.lock`.
- **Impact:** a Carina upgrade can break the test through changes to these
  internals. We had to adapt it when moving from v0.18.0 to v0.22.0.
- **Proposal:** a small public harness in `carina-plugin-host` or the SDK:
  load this component with this configuration and route, and run these `.crn`
  files through plan and apply.

## Upgrades and installation

### Lock format 5 needs an intermediate Carina release (2026-12-24)

v0.18.0 and v0.19.0 write `carina-providers.lock` format 5. From v0.22.0,
Carina reads only format 6 and asks the user to run `init` with v0.21.0
first. The message is clear, but the user has to install an extra Carina
version. Converting format 5 for a few more releases would make the upgrade
a single step.

### Upgrade cadence (2026-12-13)

The minimum provider protocol always equals the current one, so each
protocol bump requires every provider to rebuild and release, and users to
upgrade both together. The protocol went from 28 to 30 within the eight days
between v0.18.0 and v0.21.0, and has stayed at 30 through v0.23.0.
"Versioning and Compatibility" explains why older providers are rejected and
which releases speak which protocol. A note on how often to expect bumps, or
advance notice of the next one, would help third parties plan.

### The resolver ignores the system trust store (2026-12-13)

Behind a TLS-inspecting proxy, `carina init` fails for a `github.com/...`
source with `TLS negotiation failed: invalid peer certificate:
UnknownIssuer`, even when `SSL_CERT_FILE` points at the proxy's CA (checked
with the CLI). Users on corporate networks are likely to hit this. Using the
platform's trust store, or honouring `SSL_CERT_FILE`, would fix it.

## provider-release

### provider-release cannot release to a repository with Immutable Releases (2026-12-19)

- **Problem:** `github-release/action.yml` calls
  `softprops/action-gh-release` without `draft`, so the release is public as
  soon as the component and docs bundle are attached. With GitHub's
  Immutable Releases enabled, nothing can be attached after that.
- **Impact:** a provider that ships more than those two files cannot use the
  action. We also ship the `carina-sakura` wrapper, so we create the release
  ourselves (`docs/adr/0013-immutable-releases.md`).
- **Proposal:** a `draft` input, so that the caller can attach its own files
  and publish once.

### Smaller points (2026-12-13)

- The Rust version is read only from `.github/wasm-toolchain`, so it is
  duplicated in `rust-toolchain.toml`. Reading `channel` from that file when
  it is an exact version would remove the duplicate.
- The README tells callers to copy and adapt carina-provider-aws's
  `scripts/docs-bundle.py`, which expects generated pages. The "Docs Bundle"
  guide now has a generic script for hand-written pages. Pointing to it from
  the README, or shipping it in provider-release, would save writing one.

## Documentation (2026-12-13)

- **The guide is hard to find.** Neither the repository README nor
  `docs/protocol.md` links to the provider-writing guide
  (`site/src/content/providers/writing/`). We looked in those two first and
  missed it.
- **Hyphenated enum values.** `schemas.md` recommends
  `DslTransform::HyphenToUnderscore` for them, but schema validation rejects
  it on an enum with a fixed list of values (see the test
  `schema_admission_rejects_a_closed_enum_transform_before_guest_serialization`
  in `carina-plugin-sdk/src/lib.rs`). Declaring the raw values with no
  transform works: users write `server_no_public_ip` and the API gets
  `server-no-public-ip`. The guide could say so.
- **Patterns we could not find in the guide:**
  - A singleton with no server-assigned ID, such as Security Control's
    activation, of which each project has one. We use a fixed string as the
    identifier.
  - A resource the API cannot delete, only turn off or reset. We treat
    delete as "reset to default".
  - When to use `normalize_desired` rather than `with_default`. The guide
    explains how to write each, not how to choose.
- **Asserting on error messages in native tests.** `Debug` of a create
  verdict prints messages as `<provider text>`. The testing guide could show
  how to check the text.

## What worked well

- `carina-provider-github` is a small, current template. Copying its layout
  got us a buildable component quickly.
- The SDK owns the WIT, so a provider needs no `wit-bindgen` setup.
- `CreateAttempt` makes the provider say whether a failed request may have
  created something.
- Schemas are validated when built, which catches mistakes in unit tests.
- `dispatch_create`, `read`, `update` and `delete` can be called from
  `cargo test`, so the whole lifecycle runs against a local mock.
- Declared egress is easy to write and to review.
- `carina validate`, and `carina plan` with no state, need no credentials.
  We check every documentation example with the real CLI
  (`e2e/tests/docs_examples.rs`).

## Resolved or withdrawn

Nothing to do here; kept so that older references make sense.

| Entry | Outcome |
| ----- | ------- |
| No credential kind for third-party providers | Resolved by v0.22.0: `SecretMaterial`, `authorize_bearer`, `authorize_header` and `credentials:` in `export_provider!` |
| Provider block values in plain text in plans | Resolved by v0.22.0: `secret_attribute` |
| `plan` fails when the token variable is unset | Resolved by v0.22.0: omit the attribute and declare a default variable |
| No request without `Authorization` | Resolved by v0.22.0: `send_unregistered` |
| Host-side token exchange, and refresh during a run | Withdrawn. Carina decided that the host never resolves cloud credentials. A provider can now exchange and register tokens itself (we have not tried it) |
| Reading the user's tool configuration, environment variables and endpoint overrides | Withdrawn. The Provider Sandbox guide documents these limits as deliberate |
| Enum error messages suggest spellings that do not work, and fully qualified names fail with "Undefined identifier `sakura`" | Resolved in v0.23.0 (checked with the CLI) |
| `--accept-egress` refuses the absolute `file://` path from the configuration | Resolved by v0.22.0 (checked with the CLI) |
| Whether `not_found` on read means absent | Resolved: documented in "Implementing operations" |
| carina-provider-github README names an old protocol | Resolved |
| Location of `Retryability`, two `Value` types, `as_schema()` | Withdrawn: matters of taste |
| No smoke test of a `github.com/...` source before a release exists | Withdrawn: it follows from installing from releases, and a release candidate should do (not tried) |
