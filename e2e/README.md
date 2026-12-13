# End-to-end tests

The tests in `carina-provider-sakura/tests/` call the provider as native
Rust. The tests here run the built `wasm32-wasip2` component the way
Carina does:

| Test | What it proves |
| ---- | -------------- |
| `tests/carina_host.rs` | Carina's plugin host loads the component, admits its schemas, prepares requests from DSL values (including enum identifiers and blocks), and the component creates, reads, updates and deletes every resource against sakumock over the real wasi:http path. |
| `tests/docs_examples.rs` | Every `crn` snippet in `docs/registry/` and every file in `examples/` passes `carina init`, `carina validate` and `carina plan` with the real CLI and the release-built component. A snippet Carina rejects fails the test. |

Run them with:

```bash
mise run e2e
```

`scripts/e2e.sh` builds both components, uses `CARINA_BIN` when set (CI
downloads the Carina release), and otherwise builds the Carina CLI at
the pinned revision into `target/carina` once.

## Gaps

- **Endpoints and the token endpoint.** `carina_host.rs` runs a
  component built with the test-only `sakumock-e2e` feature. It ships the
  production transport (service principal key signing, token exchange,
  host registration) and only moves the endpoints to
  `http://secure.sakura.ad.jp:18951`, including sakumock's IAM token
  endpoint. The test passes a throwaway key in the provider block.
  Carina's integration-test route maps that host and port to a small
  proxy in the test, which records each `Authorization` header (the test
  checks the assertion, then the issued token), replaces it with
  sakumock's dummy HTTP Basic credentials (the SimpleMQ control plane
  accepts only Basic) and forwards to `sakumock all` on the next port.
  `sakumock all` serves each API under its path prefix (`/iam`,
  `/security-control`, `/simplemq`). Whether the production IAM endpoint
  accepts the token request is not covered (no real key in CI).
- **`carina apply` through the CLI.** The CLI denies loopback egress and
  has no test route, so it cannot reach sakumock. `docs_examples.rs`
  stops at `plan`; `carina_host.rs` drives create/update/delete through
  the same host library the CLI uses instead.
- **Real SAKURA Cloud.** Nothing here talks to SAKURA Cloud.

This is a separate Cargo workspace because it builds wasmtime and the
Carina host. Keep its Carina revision equal to the root `Cargo.toml`;
`scripts/e2e.sh` checks that.
