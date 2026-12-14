# Upstream feedback notes

Material for reporting to upstream projects, collected while building this
provider. The maintainer relays these upstream; this repository does not
file issues or contact upstream itself.

- [carina.md](carina.md): building a third-party Carina provider.
- [sakura-cloud/](sakura-cloud/README.md): SAKURA Cloud documentation
  and API specifications, from the point of view of building IaC. One
  file per API, with concrete proposals (problem, impact on IaC,
  suggested change) ahead of the dated observations. Written in
  Japanese, because SAKURA internet's staff read Japanese.
- [../guidelines/iac-friendly-api-review.md](../guidelines/iac-friendly-api-review.md):
  the same findings distilled into general review criteria for
  IaC-friendly APIs (Japanese), written so an AI reviewer can apply
  them to a new API or spec. When you add a finding, link it from the
  matching criterion.

Every file starts with a disclaimer that it was drafted by AI (Claude);
keep it.

These are living documents. Add an entry when you hit something, with a
concrete reference (file path and revision, spec path, or reproduction),
and keep the date it was observed.
