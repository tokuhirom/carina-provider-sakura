# carina-provider-sakura

SAKURA Cloud provider for [Carina](https://github.com/carina-rs/carina).

## Status

Pre-release. The provider ships as a `wasm32-wasip2` component built with
the Carina plugin SDK (Carina v0.18.0, protocol 28). See
[`docs/design.md`](docs/design.md) for the design and
[`docs/adr/`](docs/adr/) for recorded decisions.

> [!IMPORTANT]
> The component cannot authenticate to SAKURA Cloud yet: Carina's plugin
> SDK has no way to register SAKURA Cloud credentials. The provider will
> authenticate with service principal keys only
> ([ADR 0002](docs/adr/0002-service-principal-keys-only.md)). Until
> that lands upstream every API call fails with a clear error. The
> provider logic is verified against [sakumock](https://github.com/sacloud/sakumock).

## Resources

| Carina resource                         | Wraps |
| --------------------------------------- | ----- |
| `sakura.security_control.Activation`    | `POST` / `GET` / `PUT /activation` |

## Development

Rustup 1.28.0+ reads `rust-toolchain.toml` for the compiler, components
and the `wasm32-wasip2` target.

```sh
rustup toolchain install
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo build -p carina-provider-sakura --target wasm32-wasip2 --release
```

### Testing against sakumock

Tests under `carina-provider-sakura/tests/` start
`sakumock security-control` on a free loopback port. They use
`SAKUMOCK_BIN`, or `sakumock` on `PATH`, and are skipped when neither is
available. Set `SAKUMOCK_REQUIRED=1` to make a missing binary a failure
(CI does).

```sh
go install github.com/sacloud/sakumock/cmd/sakumock@v0.17.0
SAKUMOCK_REQUIRED=1 cargo test
```

### API specifications

`openapi/` holds the SAKURA Cloud portal OpenAPI specifications the API
clients are written against
(<https://manual.sakura.ad.jp/api/cloud/portal/>). They are copied as
published; refresh them from the portal rather than editing them.
