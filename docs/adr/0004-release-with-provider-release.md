# ADR 0004: Release through GitHub releases with carina-rs/provider-release

- Status: Accepted (release step amended by ADR 0013)
- Date: 2026-12-13

> **Update (2026-12-19).** The GitHub release is no longer created by
> provider-release's `github-release` action but by `release.yml` itself,
> as a draft published after every asset is attached, because the
> repository uses Immutable Releases. See
> [ADR 0013](0013-immutable-releases.md). The build is unchanged.

## Context

Users need a way to install the provider without building it. Carina
(v0.18.0) installs a provider from one of three `source` forms:

- `file://<path>`: a local component, not locked by
  `carina-providers.lock`;
- `github.com/<owner>/<repo>`: a GitHub release. `version` is a semver
  constraint matched against release tags (with or without a `v` prefix),
  the release must hold exactly one `.wasm` asset (any name), and the lock
  pins the tag, asset ID and checksum
  (carina `site/src/content/providers/writing/publishing.md`,
  `versioning.md`);
- `[host/]namespace/name`: the Carina registry. Versions are signed
  keylessly (cosign/Fulcio) by the provider's release workflow and
  published through an OIDC trusted-publisher entry. Third-party
  publishing is not open yet (`publishing.md`: "until third-party
  publishing opens neither can be used").

Carina's own providers (carina-provider-github, carina-provider-aws)
release with [carina-rs/provider-release](https://github.com/carina-rs/provider-release):
a reusable build workflow (exact Rust toolchain from
`.github/wasm-toolchain`, `cargo build --locked --release`, `vela optimize`,
docs bundle checked by the registry's `carina-docs-bundle` checker), a
`github-release` action that attaches the `.wasm` and docs archive and
refuses to replace assets with different bytes, and `publish`/`yank`
actions for the registry. Its README says the build and GitHub release
parts can be used by any provider now.

## Decision

- Release from `v*` tags with `.github/workflows/release.yml`, built on
  provider-release's `build.yml` and `github-release`, pinned by full
  commit SHA (currently `23f6930`, same SHA in `ci.yml`).
- Users install with `source = 'github.com/tokuhirom/carina-provider-sakura'`
  and a `version` constraint.
- Release assets are `carina-provider-sakura-vX.Y.Z.wasm` and
  `carina-provider-sakura-vX.Y.Z-docs.tar.gz` (provider-release's naming).
  The docs archive is ignored by `github.com/...` sources but is ready for
  the registry.
- The tag must equal `v` + the workspace version in `Cargo.toml`, because
  the provider reports `CARGO_PKG_VERSION` to Carina. A `verify` job runs
  `scripts/check-release.sh` before the build.
- `.github/wasm-toolchain` (required by provider-release) duplicates the
  Rust version in `mise.toml` and `rust-toolchain.toml`;
  `scripts/check-release.sh` (in CI and `mise run ci`) fails when they
  differ.
- Our user docs are hand-written in the docs-bundle layout under
  `docs/registry/`, so `scripts/docs-bundle.py` packages them as they are
  (reproducibly) instead of generating pages like carina-provider-aws.
- After each release, `smoke-release.yml` installs the release through
  the `github.com/...` source with the Carina CLI and runs
  `scripts/smoke-carina.sh` (init, validate, plan, apply). It can also be
  dispatched by hand for an existing release.
- Registry `publish`/`yank` jobs are left out until third-party publishing
  opens. Adding them then needs a `release` environment restricted to `v*`
  tags and a trusted-publisher entry pointing at `release.yml`; the
  existing build already produces what they sign.

## Consequences

- Releasing is: get a `vX.Y.Z` tag equal to the crate version onto
  `main`; the workflow builds, creates the release, and smoke-tests it.
  ADR 0005 automates the version bump and tag with tagpr.
- Assets of a tag are never replaced. A broken release is fixed by a new
  version, not by re-running "all jobs" on the old tag.
- provider-release is part of the release's trusted computing base. Bump
  its SHA only after reviewing the diff and checking the commit is on its
  `main`.
- Until Carina can pass SAKURA Cloud credentials to the provider, the
  smoke test expects `apply` to fail with the provider's credentials
  error; update `scripts/smoke-carina.sh` when that changes.
