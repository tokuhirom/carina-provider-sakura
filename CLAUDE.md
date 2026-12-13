# CLAUDE.md

Guidance for Claude Code when working in this repository.

## Overview

SAKURA Cloud provider for [Carina](https://github.com/carina-rs/carina),
written in Rust (see `docs/adr/0001-implement-in-rust.md`) and shipped as
a `wasm32-wasip2` component. Read `docs/design.md` before changing a
resource.

## Commands

```bash
rustup toolchain install                     # pinned toolchain from rust-toolchain.toml
cargo test                                   # unit + sakumock tests (skipped without sakumock)
SAKUMOCK_REQUIRED=1 SAKUMOCK_BIN=/path/to/sakumock cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo build -p carina-provider-sakura --target wasm32-wasip2 --release
```

## Rules

- Docs, code comments, commit messages and PR text are written in English.
- Verify API behaviour with sakumock (`sacloud/sakumock`). Every new API
  call gets a test in `carina-provider-sakura/tests/` that runs against it.
- API clients build unsigned requests only. Credentials are handled
  exclusively by a `Transport`. Never read or hold SAKURA Cloud secrets in
  request-building or resource code.
- Wire types follow the vendored specs in `openapi/`. Do not edit those
  files; refresh them from <https://manual.sakura.ad.jp/api/cloud/portal/>.
- `carina-plugin-sdk` and `carina-core` are pinned to the same carina
  revision in the workspace `Cargo.toml`. `carina-core` with `test-utils`
  / `provider-host` is a native dev-dependency only and must never enter
  the component's normal dependency graph.
- Do not add `wit-bindgen` or a copy of the Carina WIT; the SDK owns the
  bindings.
- For local development against a carina checkout, override the git
  dependency in `.cargo/config.toml` (ignored by git):

  ```toml
  [patch."https://github.com/carina-rs/carina"]
  carina-plugin-sdk = { path = "../carina/carina-plugin-sdk" }
  carina-core = { path = "../carina/carina-core" }
  ```
