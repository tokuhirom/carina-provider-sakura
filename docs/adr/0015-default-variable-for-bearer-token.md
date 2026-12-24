# ADR 0015: `SAKURA_BEARER_TOKEN` is the default of `bearer_token`

- Status: Accepted
- Date: 2026-12-25
- Amends: [ADR 0014](0014-bearer-token-is-a-secret-attribute.md) (its
  "do not declare a default variable" decision)

## Context

Since Carina v0.20.0 a provider can declare environment variables that
Carina reads when a secret attribute is omitted. ADR 0014 left this out,
because users must consent to it at `carina init`.

Carina's author tried this provider against the real SAKURA Cloud with such
a declaration (<https://mizzy.org/blog/2026/12/24/1/>), and a provider block
without credentials worked for plan, apply and destroy. The maintainer chose
to adopt it.

## Decision

Declare `credentials: { bearer_token: ["SAKURA_BEARER_TOKEN"] }` in
`export_provider!`. The documentation and examples omit `bearer_token`;
naming a variable with `env('NAME')` still works and overrides the default.

## Consequences

- With `carina-sakura`, the provider block needs only `source` and
  `version`.
- `carina init` asks for a second consent. Non-interactive runs need
  `--accept-credentials` (or `CARINA_ACCEPT_CREDENTIALS`) next to
  `--accept-egress`, also when the block names a variable itself.
- `plan` works without credentials until the first API call when the
  attribute is omitted. Naming an unset variable still fails.
