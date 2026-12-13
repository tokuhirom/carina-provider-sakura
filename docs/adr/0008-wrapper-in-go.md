# ADR 0008: Write the carina-sakura wrapper in Go

- Status: Accepted
- Date: 2026-12-13

## Context

[ADR 0007](0007-credentials-through-provider-block.md) introduces
`carina-sakura`, a native program that loads the SAKURA Cloud service
principal key, exchanges it for an access token and runs `carina`. The
provider itself is Rust ([ADR 0001](0001-implement-in-rust.md)), because
it must be a `wasm32-wasip2` component built with Carina's Rust plugin
SDK.

The wrapper has different constraints. Its whole job is SAKURA Cloud's
client-side conventions: profile location and selection (v1 and v0,
`current`, `SAKURA_PROFILE`, `SAKURA_PROFILE_DIR`, `XDG_CONFIG_HOME`,
`~/.usacloud`), field-by-field environment overrides, `private_key_path`
and its permission checks, the RFC 7523 claims, token endpoint overrides,
token caching. sacloud-sdk-go's `common/saclient` implements all of this
and is what usacloud and terraform-provider-sakura use. A Rust version
would be a reimplementation that has to track the SDK and the guide.

## Decision

Write the wrapper in Go, in `cmd/carina-sakura` as its own Go module, on
`github.com/sacloud/sacloud-sdk-go/common/saclient`. It calls
`Client.SetEnviron(os.Environ())` and `Client.GetAuth`, which loads the
profile and environment and performs the token exchange, then execs
`carina`.

Go is pinned in `mise.toml` with the Rust toolchain, `mise run test`
also runs `go test` (against sakumock's IAM token endpoint), and the
release workflow attaches `carina-sakura-<tag>-<os>-<arch>.tar.gz`
binaries built with `CGO_ENABLED=0`.

## Consequences

- The wrapper behaves exactly like other SAKURA Cloud tools, including
  future profile changes, by updating one dependency.
- The repository has two languages. They do not share code: the provider
  never sees the key, and the wrapper never talks to Carina beyond
  setting `SAKURA_BEARER_TOKEN` and exec.
- Contributors need Go only to work on the wrapper; `mise install`
  provides it.
