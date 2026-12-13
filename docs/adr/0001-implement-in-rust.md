# ADR 0001: Implement the provider in Rust

- Status: Accepted
- Date: 2026-12-13

## Context

This repository provides SAKURA Cloud resources to
[Carina](https://github.com/carina-rs/carina). Two languages were
considered:

- **Go**, because SAKURA Cloud's official client library,
  [sacloud-sdk-go](https://github.com/sacloud/sacloud-sdk-go), is written
  in Go and already wraps every API this provider will need.
- **Rust**, because Carina and every existing provider
  (`carina-provider-aws`, `carina-provider-awscc`,
  `carina-provider-github`) are written in Rust.

The relevant facts about Carina at v0.18.0 (provider protocol 28):

1. **Providers are WebAssembly components only.** The host loads
   `wasm32-wasip2` components that implement the `carina:provider` WIT
   world. There is no out-of-process (native binary / RPC) provider mode.
   Standard Go cannot produce WASI preview 2 components with custom WIT
   exports; a Go provider would have to be built with TinyGo and
   `wit-bindgen-go`.
2. **The plugin SDK is far more than WIT bindings.** `carina-plugin-sdk`
   (about 11k lines of Rust) builds and validates resource schemas through
   `carina-core`, implements the typed create / poll / resume state
   machines, registers credential material for redaction, and emits the
   `carina:egress` custom section the host requires. Schemas cross the
   boundary as JSON whose shape is defined by `carina-core`'s Rust types,
   not by a published specification.
3. **The protocol moves fast and old providers are rejected.** The
   minimum supported provider protocol equals the current one (28 at
   v0.18.0). Every protocol bump requires providers to rebuild against the
   matching SDK.
4. **Credential support is an upstream change in either language.** The
   SDK can only transmit requests authorized with host-registered
   material, currently AWS sessions and GitHub bearer tokens. SAKURA
   Cloud's HTTP Basic credentials need a new WIT material variant whatever
   the provider is written in.
5. **sacloud-sdk-go is not known to work under TinyGo / WASI HTTP.** It
   depends on `net/http`, which TinyGo's `wasip2` target does not provide
   as a working client without a separate WASI HTTP transport. This was
   not verified.

## Decision

Implement the provider in Rust on top of `carina-plugin-sdk`, following
the structure of `carina-provider-github`. Write the SAKURA Cloud API
clients in this repository from the published OpenAPI specifications.

## Consequences

- The provider tracks Carina's protocol by bumping one pinned SDK
  revision, exactly like the other providers, and can reuse their CI,
  release pipeline (`carina-rs/provider-release`) and conventions.
- Schema validation, identity rules and the create state machine are
  checked at compile time and by `carina-core` instead of by hand-written
  JSON.
- sacloud-sdk-go cannot be reused. Each API needs a small client here
  (the Security Control client is about 300 lines). The OpenAPI files are
  vendored under `openapi/` so the wire types can be reviewed against
  them, and behaviour is verified against
  [sakumock](https://github.com/sacloud/sakumock), which serves the same
  portal specifications.
- Generating clients from OpenAPI (for example with a Rust generator) can
  be evaluated later if the hand-written clients become a burden.
