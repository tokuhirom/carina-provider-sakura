# AGENTS.md

Guidance for coding agents (Claude Code, Codex, and others) working in
this repository.

## Overview

SAKURA Cloud provider for [Carina](https://github.com/carina-rs/carina),
written in Rust (see `docs/adr/0001-implement-in-rust.md`) and shipped as
a `wasm32-wasip2` component. Read `docs/design.md` before changing a
resource, and follow `docs/adding-a-resource.md` when adding one. Every
resource needs a user-facing page under `docs/registry/resources/`.
Credentials reach the component as an access token in the provider
block (`bearer_token`); the Go wrapper `cmd/carina-sakura` obtains it
from the SAKURA profile with sacloud-sdk-go (ADR 0007, ADR 0008). Follow SAKURA Cloud's tool conventions (profiles, `SAKURA_*` variables,
service keys) as summarized in `docs/sacloud-conventions.md`.

## Commands

Tools and tasks live in `mise.toml`; versions are pinned in `mise.lock`.

```bash
mise install      # Rust and Go toolchains + sakumock
mise run test     # unit + sakumock tests, Rust and Go (SAKUMOCK_REQUIRED=1)
mise run lint     # fmt --check + clippy -D warnings, gofmt + go vet
mise run wasm     # wasm32-wasip2 release build
mise run ci       # all of the above
mise run lock     # refresh mise.lock after changing a tool version
mise run codegen  # regenerate API clients from openapi/
mise run e2e      # component in Carina's host and CLI (see e2e/README.md)
mise run release-check  # toolchain files agree, docs bundle is valid
mise run smoke file <wasm>  # drive a component through the carina CLI
```

Add new developer commands as mise tasks. Keep the Rust version in
`mise.toml`, `rust-toolchain.toml` and `.github/wasm-toolchain` equal.

Releases: tagpr's release pull request bumps the version and merging it
tags and releases (ADR 0004, ADR 0005). Do not bump
`[workspace.package] version`, edit `CHANGELOG.md`, push tags, or create
GitHub releases yourself unless the maintainer asks.

Release notes are the merged pull requests' titles, grouped by label
(`.github/release.yml`). So every pull request gets at least one label,
and its title says what changes for users (name the resources, and say
what was renamed or removed):

| Label | Use for | Version bump |
| ----- | ------- | ------------ |
| `breaking-change` | Users must change their configuration (rename, removal, changed type) | minor |
| `minor` | Support for a new SAKURA Cloud service (a new API, not another resource of a supported one) | minor |
| `enhancement` | New resource, attribute or capability for a supported service | patch |
| `bug` | Fixes | patch |
| `documentation` | Docs-only changes | patch |
| `internal` | CI, release, tooling, refactoring (left out of the notes) | patch |

Add labels with `gh api repos/tokuhirom/carina-provider-sakura/issues/<n>/labels -f 'labels[]=<label>'`.
When a release includes a `breaking-change`, add an "Upgrade notes"
section to `CHANGELOG.md` on tagpr's release branch before merging it.

## Rules

- Docs, code comments, commit messages and PR text are written in English.
  Exception: feedback for SAKURA internet (`docs/feedback/sakura-cloud/`)
  is written in Japanese, because their staff read Japanese, and so is
  the API review guideline distilled from it
  (`docs/guidelines/iac-friendly-api-review.md`). Carina feedback stays
  in English.
- Do not number Markdown section headings (`## 1. Foo`): numbers drift
  when sections move. Link to sections by heading or by an explicit
  `<a id="...">` with a descriptive name. (ADR file numbers are fine.)
- Every feedback file starts with a disclaimer that it was drafted by AI
  (Claude) and may contain mistakes or guesses: in Japanese for the
  SAKURA Cloud files, in English for Carina. Keep it when you edit them.
- When Carina or SAKURA Cloud docs/specs make something hard, add a dated
  entry with concrete references to `docs/feedback/carina.md` or to the
  API's file under `docs/feedback/sakura-cloud/` (one file per API;
  issues that span APIs go in its `README.md`). When the fix is clear,
  also write it as a proposal there (problem, impact on IaC, suggested
  API change) and list it in the README's table. Never contact upstream
  yourself; the maintainer relays these.
- Verify API behaviour with sakumock (`sacloud/sakumock`). Every new API
  call gets a test in `carina-provider-sakura/tests/` that runs against it.
- API clients build unsigned requests only. Credentials are handled
  exclusively by a `Transport`. Never read or hold SAKURA Cloud secrets in
  request-building or resource code.
- API clients are generated from the vendored specs in `openapi/` by
  `xtask` (ADR 0003). Never edit `carina-provider-sakura/src/generated/`;
  change the spec or the generator and run `mise run codegen`. Do not edit
  the specs either; refresh them from
  <https://manual.sakura.ad.jp/api/cloud/portal/>.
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
