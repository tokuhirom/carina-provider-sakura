# ADR 0005: Version and tag releases with tagpr

- Status: Accepted
- Date: 2026-12-13

## Context

ADR 0004 starts a release from a `v*` tag whose name must equal
`[workspace.package] version`. Doing that by hand means a version-bump
pull request, then a tag pushed from a local checkout, and no changelog.
The maintainer asked to use [tagpr](https://github.com/Songmu/tagpr).

tagpr keeps one release pull request open for unreleased changes on
`main`: it bumps the version file and writes `CHANGELOG.md` from GitHub's
generated release notes. Merging the pull request makes tagpr tag the
merge commit. Things that matter here:

- A tag pushed with the workflow's `GITHUB_TOKEN` does not trigger
  `on: push: tags` workflows. tagpr's docs offer two layouts: run the
  release steps in the tagpr workflow, or give tagpr a GitHub App token so
  the tag push triggers a separate workflow.
- provider-release derives asset names and the release from
  `GITHUB_REF_NAME`, and its future registry `publish` step requires
  `GITHUB_REF == refs/tags/v<version>` and signs with the identity
  `release.yml@refs/tags/v<version>`. Running it from the tagpr workflow
  (ref `refs/heads/main`) breaks both.
- GitHub does start runs for `workflow_dispatch` events created with
  `GITHUB_TOKEN`, and a dispatch on a tag ref runs with
  `GITHUB_REF=refs/tags/v<version>`.
- tagpr replaces the first occurrence of the current version in the
  version file and does not touch `Cargo.lock`, which builds read with
  `--locked`.

## Decision

- `.github/workflows/tagpr.yml` runs tagpr on pushes to `main` with
  `GITHUB_TOKEN`. When tagpr reports a new tag, the same job runs
  `gh workflow run release.yml --ref <tag>`. No GitHub App or PAT is
  needed.
- `release.yml` accepts `workflow_dispatch` (and still `push` of `v*`
  tags for hand-made tags). Its `verify` job refuses non-tag refs.
- `.tagpr`: `versionFile = Cargo.toml`, `vPrefix = true`,
  `changelog = true`, `release = false` (provider-release creates the
  GitHub release together with its assets), and
  `postVersionCommand = python3 scripts/sync-cargo-lock.py`, which updates
  the workspace package's version in `Cargo.lock` without network access.
- The workspace version starts at `0.0.0` because no tag exists; tagpr
  then starts from `v0.0.0`. The first release pull request proposes
  `v0.0.1`; add the `tagpr:minor` label to it (or edit the version in it)
  to release `v0.1.0` instead.
- `.github/release.yml` defines the release-note categories.
- Amendment (2026-12-13, maintainer's rule): a pull request that adds
  support for a new SAKURA Cloud service bumps the minor version. Such
  pull requests carry the `minor` label (`.tagpr` `minorLabels`); tagpr
  sees it on the merged pull request and adds `tagpr:minor` to the
  release pull request. Other changes stay patch releases. The label is
  set when the pull request is opened, or added later while it is
  unreleased.
- Amendment (2026-12-13): release notes. GitHub generates them from
  pull request titles grouped by label, so every pull request carries one
  of `breaking-change`, `minor`, `enhancement`, `bug`, `documentation` or
  `internal` (left out of the notes), enforced by
  `.github/workflows/release-label.yml`. Before 1.0, `breaking-change`
  also bumps the minor version (`minorLabels = minor,breaking-change`).
  Releases with breaking changes get an "Upgrade notes" section in
  `CHANGELOG.md`, added on the release branch before merging.

## Consequences

- Releasing is: merge the tagpr pull request. The version bump, changelog,
  tag, release, and smoke test follow.
- Pull requests that tagpr opens or updates with `GITHUB_TOKEN` get CI
  runs that wait for approval by a user with write access. The release
  build itself still runs (via dispatch).
- The repository must allow GitHub Actions to create pull requests
  (Settings > Actions > General > Workflow permissions).
- `[workspace.package] version` must stay the first thing in `Cargo.toml`
  that matches the current version string.
- When registry publishing is added, `release.yml` cannot tell yank from
  release by `github.event_name` alone, as provider-release's example does,
  because releases also arrive as `workflow_dispatch`; use a dispatch
  input to select yank.
