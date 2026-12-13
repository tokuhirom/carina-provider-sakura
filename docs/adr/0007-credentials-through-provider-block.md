# ADR 0007: Credentials through the provider block and a profile wrapper

- Status: Accepted
- Date: 2026-12-13
- Amends: [ADR 0002](0002-service-principal-keys-only.md),
  [ADR 0006](0006-credentials-from-sakura-profiles.md) (supersedes its
  "the host resolves credentials" and "secrets are never provider block
  attributes" parts)

## Context

ADR 0002 and ADR 0006 assumed the provider could not send authenticated
requests until Carina added a SAKURA Cloud credential kind, and proposed
that the Carina host read the SAKURA profile and exchange the token.

The maintainer checked with Carina's author: a third-party provider can
receive a token today through provider block attributes, for example
`api_token = env('ACME_TOKEN')`. The caveat is that provider block values
appear in plain text in `carina plan --json` and in saved plans; Carina
intends to protect them on its side.

Checked against Carina at the pinned revision (`eabef88`, v0.18.0):

- Provider block attributes declared by `provider_config_attribute_types`
  reach the component's `validate_config` and `initialize` as strings.
  `env()` is evaluated by the CLI, which sees the user's environment.
- `secret()` is rejected in provider configuration
  (`[secret-position] secret() and decrypt() cannot be used in provider
  or backend configuration`).
- An unset variable in `env()` fails `plan`, even when the plan needs no
  credentials.
- `carina plan` (text) does not print provider attributes;
  `carina plan --json` does, including the private key.
- The SDK sends a request only after authorizing it with registered
  material. `GithubTokenMaterial` accepts any string and sets
  `Authorization: Bearer <value>`; registering a value only makes the host
  redact it from diagnostics. So a provider can register and send any
  bearer token it obtains.
- The SDK has no way to send a request *without* an `Authorization`
  header, so the RFC 7523 token request also carries one.
- The component cannot read files, and gets only `HOME` and `RUST_LOG`
  from the environment, so it cannot read the SAKURA profile or
  `private_key_path` itself.

## Decision

**Provider block attributes.** The `provider sakura` block takes the
service principal key as three string attributes named after the profile's
`credentials` keys (sacloud/guide profile v1):

```crn
provider sakura {
  service_principal_id      = env('SAKURA_SERVICE_PRINCIPAL_ID')
  service_principal_key_kid = env('SAKURA_SERVICE_PRINCIPAL_KEY_KID')
  private_key               = env('SAKURA_PRIVATE_KEY')
}
```

They are given together or not at all. `validate_config` checks that and
parses the key (PKCS#8 or PKCS#1 PEM). Without them, `validate` and
`plan` still work and the first API request fails with a message that
names the attributes.

**Exchange inside the component.** `ServicePrincipalTransport` signs an
RS256 assertion with the claims sacloud-sdk-go uses (`iss` = `sub` =
service principal ID, `aud` = token endpoint, `kid` header, 10 minutes,
`nbf` 60 s back), posts it to the IAM token endpoint, and sends API
requests with the returned bearer token. The token is cached until 60 s
before it expires and refreshed once on `401`. The assertion and the
token are registered with the host (as the SDK's GitHub-token material,
its only bearer kind) before use, so the host redacts them. The token
request carries the assertion both in its form body and, because the SDK
requires an `Authorization` header, as a bearer token. Signing uses the
pure-Rust `rsa` crate, which builds for `wasm32-wasip2`.

Credentials stay inside the transport: request-building and resource code
still never see them (AGENTS.md).

**`carina-sakura` wrapper for profiles.** A small native Rust binary in
this repository (`carina-sakura/`) resolves the key the way SAKURA Cloud
tools do, exports it as `SAKURA_SERVICE_PRINCIPAL_ID`,
`SAKURA_SERVICE_PRINCIPAL_KEY_KID` and `SAKURA_PRIVATE_KEY`, and runs
`carina` (or `$CARINA_BIN`) with its arguments unchanged:

1. `SAKURA_*` environment variables, field by field (including
   `SAKURA_PRIVATE_KEY_PATH` and the older `SAKURA_SERVICE_PRINCIPAL_KEY_ID`).
2. The selected profile: directory from `SAKURA_PROFILE_DIR`,
   `SAKURACLOUD_PROFILE_DIR`, `USACLOUD_PROFILE_DIR`, `$XDG_CONFIG_HOME`,
   `~/.config/sakura`, `~/.usacloud` (sacloud-sdk-go's
   `lookupProfileDir`); name from `SAKURA_PROFILE`, then `current`, then
   `default`; `config.yaml` (v1), else `config.json` (v0).
   `private_key_path` is read by the wrapper.

An API-key-only configuration is an error (ADR 0002). With nothing
configured the wrapper warns and runs `carina` anyway, so `validate` and
`fmt` work. It is Rust so it shares the workspace, toolchain and release;
release builds attach `carina-sakura-<tag>-<target>.tar.gz` for Linux and
macOS, and `cargo install --git` works from source.

## Consequences

- The provider can manage real SAKURA Cloud resources with Carina v0.18.0.
  The end-to-end test runs this exact path in Carina's host against
  sakumock's IAM token endpoint.
- **The private key is in plain text in `carina plan --json` and saved
  plans** until Carina protects provider block values. The documentation
  says so; users should not share those outputs. Recorded in
  [feedback/carina.md](../feedback/carina.md).
- Whether the production token endpoint accepts the extra
  `Authorization: Bearer <assertion>` header has not been verified (no
  real key in CI). If it is rejected, the fix is upstream: a way to send
  a request without registered material, or a host-performed exchange.
- The endpoint overrides of the profile (`endpoints.*`) are not used: the
  component's egress is fixed to `secure.sakura.ad.jp`.
- ADR 0006's host-resolved proposal stays in the feedback as a better
  long-term shape (no key in plans, no wrapper), but nothing waits on it.
