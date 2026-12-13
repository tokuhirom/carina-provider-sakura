#!/usr/bin/env bash
# End-to-end tests: the built component in Carina's real plugin host and CLI.
#
#   e2e/tests/carina_host.rs    create/read/update/delete of every resource
#                               through Carina's plugin host, against sakumock
#   e2e/tests/docs_examples.rs  every .crn snippet in docs/registry/ and
#                               examples/ through `carina init/validate/plan`
#
# Uses CARINA_BIN when set; otherwise builds the Carina CLI at the revision
# pinned in Cargo.toml into target/carina (slow the first time, then cached).
set -euo pipefail
cd "$(dirname "$0")/.."

rev=$(sed -n 's/^carina-plugin-sdk = .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml)
[[ -n "$rev" ]] || { echo "cannot find the carina revision in Cargo.toml" >&2; exit 1; }
if ! grep -q "rev = \"$rev\"" e2e/Cargo.toml; then
  echo "e2e/Cargo.toml must pin carina at $rev, like Cargo.toml" >&2
  exit 1
fi

if [[ -z "${CARINA_BIN:-}" ]]; then
  CARINA_BIN=$PWD/target/carina/bin/carina
  stamp=$PWD/target/carina/rev
  if [[ ! -x "$CARINA_BIN" || "$(cat "$stamp" 2>/dev/null)" != "$rev" ]]; then
    echo "Building the Carina CLI at $rev (once)..."
    cargo install --locked --force --git https://github.com/carina-rs/carina --rev "$rev" \
      carina-cli --root target/carina
    echo "$rev" > "$stamp"
  fi
fi
export CARINA_BIN

# The component users get, and a test-only build that can reach sakumock.
cargo build --locked -p carina-provider-sakura --target wasm32-wasip2 --release
CARGO_TARGET_DIR=target/e2e cargo build --locked -p carina-provider-sakura \
  --target wasm32-wasip2 --release --features sakumock-e2e
export SAKURA_RELEASE_WASM=$PWD/target/wasm32-wasip2/release/carina-provider-sakura.wasm
export SAKURA_E2E_WASM=$PWD/target/e2e/wasm32-wasip2/release/carina-provider-sakura.wasm

cargo test --locked --manifest-path e2e/Cargo.toml -- --nocapture "$@"
