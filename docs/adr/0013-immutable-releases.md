# ADR 0013: Publish releases as drafts for Immutable Releases

- Status: Accepted
- Date: 2026-12-19

## Context

The maintainer is enabling GitHub
[Immutable Releases](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases)
on their repositories (tracked in #82). Once a release is published,
its assets can no longer be added, replaced or deleted, and its tag can
no longer be moved or reused.

`release.yml` (ADR 0004) published the release in provider-release's
`github-release` action with the component and docs bundle, and the
`wrapper` job then added the `carina-sakura` archives with
`gh release upload`. With Immutable Releases that upload is refused, and
a failed wrapper build would leave a published release without the
wrapper. `github-release` (at `23f6930`) has no draft option: it calls
`softprops/action-gh-release` without `draft`.

## Decision

- Keep provider-release's reusable `build.yml` for the component and
  docs bundle (ADR 0004 unchanged there).
- Build the wrapper archives in parallel with it and hand them over as an
  artifact.
- A `release` job in `release.yml` downloads all three artifacts, creates
  the release as a draft with generated notes and every asset attached
  (`gh release create --draft`), and publishes it last
  (`gh release edit --draft=false`). Nothing is published unless every
  build succeeded.
- `github-release`'s guarantee that a tag's assets are never replaced is
  kept: the job refuses to run for a tag that already has a published
  release. A draft left by a failed run is deleted and recreated.
- `smoke-release.yml` runs after the release is published, as before.
- If provider-release gains a draft mode, switch back to its
  `github-release` action (see `docs/feedback/carina.md`).

## Consequences

- The release appears in one step with all its assets; there is no
  window where users see a release without the wrapper.
- `release.yml` owns a few lines of release logic that provider-release
  used to provide, so changes to provider-release's release step (for
  example registry publishing) have to be mirrored here.
- A failed release is retried by running `release.yml` again on the tag
  while the release is still a draft; a published release is fixed only
  by a new version, as before.
