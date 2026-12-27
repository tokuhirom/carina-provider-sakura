# ADR 0016: Build with Rust 1.100 and require Carina v0.23.1

- Status: Accepted
- Date: 2026-12-27

## Context

The `wasm32-wasip2` standard library of Rust 1.100 imports `exit-with-code`
of `wasi:cli/exit`. Carina v0.23.0 and earlier do not link that function
and refuse the component. Carina v0.23.1 links it (carina-rs/carina#4869).
The provider protocol is still 30, so v0.21.0 to v0.23.0 would otherwise
load the provider.

## Decision

Move the toolchain to Rust 1.100.1 and the pinned Carina revision, the test
host and the CLI used in CI to v0.23.1, as the maintainer asked once the
fix was released. Staying on Rust 1.99.x would keep the older Carina
releases working, but would hold the toolchain back for them.

## Consequences

- Provider releases after v0.4.1 need Carina v0.23.1 or later. The version
  table in the registry docs says so.
- Users must upgrade Carina, so the change is released as a
  `breaking-change` (minor version). A `'~0.4'` constraint then keeps
  resolving to v0.4.x, which older Carina releases can load.
