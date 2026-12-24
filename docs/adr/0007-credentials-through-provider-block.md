# ADR 0007: An access token through the provider block, from a wrapper

- Status: Accepted
- Date: 2026-12-13
- Amended by: [ADR 0014](0014-bearer-token-is-a-secret-attribute.md)
  (Carina now keeps the token out of plans)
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
  `carina plan --json` does.
- The SDK sends a request only after authorizing it with registered
  material. `GithubTokenMaterial` accepts any string and sets
  `Authorization: Bearer <value>`; registering a value only makes the host
  redact it from diagnostics.
- The SDK cannot send a request *without* an `Authorization` header, so a
  component that performed the RFC 7523 token exchange itself would have
  to send its token request with a bearer header too.
- The component cannot read files, and gets only `HOME` and `RUST_LOG`
  from the environment, so it cannot read the SAKURA profile or
  `private_key_path`.

A first version of this decision signed and exchanged the key inside the
component. The maintainer chose to move all of that into the wrapper.

## Decision

**The wrapper turns the key into an access token.** `carina-sakura`
(`cmd/carina-sakura`, written in Go on sacloud-sdk-go, see
[ADR 0008](0008-wrapper-in-go.md)) loads the service principal key exactly
as SAKURA Cloud's own tools do (`SAKURA_*` variables, then the selected
profile, v1 or v0, including `private_key_path`), exchanges it for an
access token with `saclient.Client.GetAuth`, and runs `carina` (or
`$CARINA_BIN`) with the token in `SAKURA_BEARER_TOKEN` and its arguments
unchanged. It prints when the token expires. An API-key-only setup is an
error (ADR 0002). With nothing configured it warns and still runs
`carina`, so `validate` and `fmt` work. An existing `SAKURA_BEARER_TOKEN`
is passed through, for CI that obtains a token another way.

**The provider block takes only the token.**

```crn
provider sakura {
  bearer_token = env('SAKURA_BEARER_TOKEN')
}
```

The attribute is `bearer_token`, not `access_token`, because in SAKURA
Cloud's conventions `access_token` / `SAKURA_ACCESS_TOKEN` is the API key
ID. Without it, `validate` and `plan` with no state still work and the
first API request fails with a message naming the attribute.

**The component sends it.** `BearerTokenTransport` registers the token
with the host once (as the SDK's GitHub-token material, its only bearer
kind) and sends every request with it. A `401` becomes an error telling
the user to run `carina-sakura` again for a fresh token; the component
cannot refresh, since it never sees the key. Request-building and
resource code still never see credentials (AGENTS.md).

## Consequences

- The provider can manage real SAKURA Cloud resources with Carina v0.18.0.
  The component holds no private key and makes no token request, so the
  extra-bearer-header problem does not arise.
- **The access token is in plain text in `carina plan --json` and saved
  plans** until Carina protects provider block values. It is short-lived,
  unlike the private key. The documentation warns users not to share
  those outputs.
- **Token lifetime limits a run.** The token is valid for the lifetime the
  IAM token endpoint returns (`expires_in`; sacloud-sdk-go assumes one
  hour when absent). A `carina apply` that runs longer, or a saved plan
  applied later, fails with the `401` message once it expires; re-run it
  through `carina-sakura`. Long-running operations are rare for the
  current resources.
- Users run `carina-sakura` instead of `carina`. Without it they can set
  `SAKURA_BEARER_TOKEN` themselves, which keeps CI flexible.
- The profile's `endpoints.*` overrides are not used by the component:
  its egress is fixed to `secure.sakura.ad.jp`. The wrapper honours the
  token endpoint override (`SAKURA_TOKEN_ENDPOINT`) through the SDK.
- ADR 0006's host-resolved proposal stays in the feedback as the better
  long-term shape (no token in plans, no wrapper, refresh during long
  applies), but nothing waits on it.
