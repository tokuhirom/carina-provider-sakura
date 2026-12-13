# ADR 0003: Generate API clients with an in-repo generator (types by typify)

- Status: Accepted
- Date: 2026-12-13

## Context

The provider will wrap many SAKURA Cloud APIs. Their OpenAPI documents
are published on the portal (<https://manual.sakura.ad.jp/api/cloud/portal/>)
and vendored under `openapi/`. Hand-writing a client per API (as the first
Security Control client was) does not scale and drifts from the specs.

What the clients must fit:

- **Mixed spec versions.** Of the 18 portal documents sakumock ships,
  11 are OpenAPI 3.0.x and 7 are 3.1.0. Security Control is 3.1 and uses
  `oneOf` unions with a `discriminator`.
- **Our transport seam.** Clients build unsigned `http::Request`s and a
  synchronous `Transport` signs and sends them (`docs/design.md`,
  ADR 0002). In the Carina host that transport is WASI HTTP inside a
  `wasm32-wasip2` component; there is no async runtime or `reqwest`.
- **The IaaS API has no OpenAPI document.** Servers, disks, switches and
  friends are defined by a Go DSL inside sacloud-sdk-go
  (`api/iaas/internal/define`). No generator choice covers them.

Options considered:

1. **progenitor** (Oxide). Generates idiomatic clients, but parses specs
   with the `openapiv3` crate (OpenAPI 3.0 only) and emits `async`
   `reqwest` code. It would not read the 3.1 specs and would bypass the
   `Transport` seam.
2. **openapi-generator** (Java). Rust templates target `reqwest`/`hyper`,
   need a JVM in the toolchain, and support 3.1 only partially.
3. **Keep hand-writing clients.** No generator to maintain, but every API
   and every spec update is manual work.
4. **In-repo generator, types by typify.** A small `xtask` reads the spec,
   hands `components.schemas` to
   [typify](https://github.com/oxidecomputer/typify) for the Rust types,
   and emits one method per operation that builds a request for the
   `Transport`.

## Decision

Option 4. `cargo run -p xtask -- codegen` (`mise run codegen`) writes one
module per API to `carina-provider-sakura/src/generated/`. The generated
code is committed and CI fails when it is stale (`mise run codegen-check`),
so building the component never runs the generator.

- Types: typify (JSON Schema → serde types). OpenAPI 3.0 `nullable` is
  rewritten to a JSON Schema type union first; `discriminator` is dropped
  because every union member pins its tag with a single-value `enum`.
- Operations: generated methods on `Client<'_, T: Transport>` that set
  path parameters (percent-encoded, dots included), query parameters and
  JSON bodies, and decode the first `2xx` JSON response. Shared behaviour
  (request assembly, error mapping, `ApiError`) is hand-written in
  `src/openapi_runtime.rs`.
- Scope: only what the portal specs use. Unsupported constructs (header
  or cookie parameters, non-JSON bodies, external `$ref`s) fail generation
  instead of producing a partial client.

## Consequences

- Adding an API is: vendor its spec, add it to `APIS` in
  `xtask/src/codegen.rs`, run `mise run codegen`, and add sakumock tests.
- Credentials stay out of generated code; the `Transport` seam is kept.
- typify renders `oneOf` unions as `#[serde(untagged)]` enums. Decoding is
  correct because each member's tag is a single-value enum, but error
  messages for invalid payloads are less precise than an internally
  tagged enum would give. Emitting tagged enums from `discriminator` is a
  possible generator improvement.
- Generated types bring `chrono` (for `date-time`) and `json-serde`
  (typify's `Option` helpers) into the component.
- The generator is ours to maintain, including typify upgrades, which
  have changed its API between minor versions.
- The IaaS API still needs hand-written clients (or a separate generator
  over sacloud-sdk-go's DSL) when the provider reaches it.
