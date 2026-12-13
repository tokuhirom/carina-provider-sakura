#!/usr/bin/env bash
# Check the inputs of a release.
#
#   scripts/check-release.sh          # toolchain files agree
#   scripts/check-release.sh v0.1.0   # ...and the tag matches the crate version
#
# The provider reports CARGO_PKG_VERSION to Carina, and Carina matches a
# `version` constraint against release tags, so the two must agree.
# provider-release builds with the Rust version in .github/wasm-toolchain,
# which must equal the one developers use (mise.toml, rust-toolchain.toml).
set -euo pipefail
cd "$(dirname "$0")/.."

fail() {
  printf '::error::%s\n' "$1" >&2
  exit 1
}

wasm_toolchain=$(< .github/wasm-toolchain)
rustup_toolchain=$(sed -n 's/^channel *= *"\(.*\)"$/\1/p' rust-toolchain.toml)
mise_toolchain=$(sed -n 's/^rust *= *{ *version *= *"\([^"]*\)".*/\1/p' mise.toml)

[[ -n "$rustup_toolchain" ]] || fail "could not read channel from rust-toolchain.toml"
[[ -n "$mise_toolchain" ]] || fail "could not read the rust version from mise.toml"
if [[ "$wasm_toolchain" != "$rustup_toolchain" || "$wasm_toolchain" != "$mise_toolchain" ]]; then
  fail "Rust versions differ: .github/wasm-toolchain=$wasm_toolchain rust-toolchain.toml=$rustup_toolchain mise.toml=$mise_toolchain"
fi
echo "Rust toolchain: $wasm_toolchain"

if [[ $# -gt 0 ]]; then
  tag=$1
  version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"$/\1/p' Cargo.toml)
  [[ -n "$version" ]] || fail "could not read [workspace.package] version from Cargo.toml"
  [[ "$tag" == "v$version" ]] || fail "tag $tag does not match the crate version $version (expected v$version)"
  echo "Tag $tag matches crate version $version"
fi
