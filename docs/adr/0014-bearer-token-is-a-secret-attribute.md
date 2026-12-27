# ADR 0014: `bearer_token` is a secret provider attribute

- Status: Accepted
- Date: 2026-12-24
- Amends: [ADR 0007](0007-credentials-through-provider-block.md) (its
  "plain text in plans" consequence no longer applies)
- Amended by: [ADR 0015](0015-default-variable-for-bearer-token.md)
  (declares a default variable)

## Context

ADR 0007 passes the access token through the provider block and accepted
that `carina plan --json` and saved plans contained it in plain text until
Carina protected provider block values. Carina does so since protocol 29
(v0.20.0): a provider declares a configuration attribute with
`secret_attribute`, `Required` or `Optional`. Moving to Carina v0.22.0
(protocol 30) makes that available here.

Checked with the Carina v0.22.0 CLI and this provider:

- `plan --json` and saved plans contain only the variable name and an
  Argon2id hash of the value.
- Only a direct `env('NAME')` is accepted; a literal is a validation error.
- `validate` no longer reads the variable. `plan` still fails when a
  variable named in the block is unset.
- **`apply <saved plan>` recomputes the hash and refuses the plan when the
  value changed** (`secret attribute bearer_token changed since the plan
  was created`). Corrected 2026-12-25: this ADR first said that
  `carina-sakura` obtains a new token on every run. That holds only when
  the key comes from environment variables with no profile. With a SAKURA
  profile, sacloud-sdk-go caches the token in the profile directory and
  reuses it until 30 seconds before it expires, so separate `plan --out`
  and `apply` runs work until then
  (`TestTokenAcrossRuns` in `cmd/carina-sakura/main_test.go`).

Carina can also read declared default variables when the attribute is
omitted (`credentials:` in `export_provider!`), after a separate consent at
`carina init`.

## Decision

- Declare `bearer_token` as an `Optional` secret. Optional keeps `plan` with
  no state working without credentials, as before.
- Accept the saved-plan restriction. Not writing a live credential to disk
  matters more, and one `carina-sakura` run can cover both steps
  (documented under Authentication in the registry docs). The restriction
  is recorded in [feedback/carina.md](../feedback/carina.md).
- Do not declare a default variable. It would only save the
  `bearer_token = env('SAKURA_BEARER_TOKEN')` line, and every user would
  have to give a second consent (`--accept-credentials` in CI).

## Consequences

- Plans no longer contain the token.
- A literal token in the provider block, which was never documented, stops
  working.
- Saved plans must be applied with the token they were made with.
- The provider needs Carina v0.21.0 or later (protocol 30).
