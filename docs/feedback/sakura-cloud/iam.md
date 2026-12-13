# Feedback for SAKURA Cloud: IAM (`/cloud/api/iam/1.0`)

Part of the [SAKURA Cloud feedback](README.md). Proposals give the
problem, its impact on infrastructure as code and the suggested change;
observations are the dated log (JST) behind them.

## Proposals

Cross-cutting proposals that also apply here: [Idempotent creates](README.md#2-idempotent-creates), [Full resource state in create requests](README.md#7-full-resource-state-in-create-requests), [Single-item reads](README.md#14-single-item-reads), [One type per field, in both directions](README.md#16-one-type-per-field-in-both-directions), [Valid, consistent schemas](README.md#19-valid-consistent-schemas).

### 4. Per-binding writes, or concurrency control, for IAM policies

**Problem.** Project, folder and organization policies
(`/projects/{id}/iam-policy`, `/folders/{id}/iam-policy`,
`/organization-iam-policy`, `/organization-id-policy`) can only be read
and replaced as a whole document. There is no etag and no `DELETE`.

**Impact on IaC.** A configuration must own the target's whole policy:
two configurations (or a configuration and the control panel) that each
grant one role overwrite each other without noticing. Removing the
resource can only empty the policy, which can lock out the credentials
the tool runs with.

**Proposal.** Add `POST .../iam-policy/bindings` and
`DELETE .../iam-policy/bindings` (add or remove one role-principal
pair), and return an `etag` that `PUT` checks (`If-Match`) so whole
document writes cannot silently drop concurrent changes.

## Observations

References are to `iam/openapi/openapi.yaml` of sakumock v0.17.0, vendored
as `openapi/iam-api.yaml`.

- **`Folder` requires a property it never declares (2026-12-13).** The
  `Folder` schema lists `type` under `required` but has no `type`
  property, and the API (as modelled by sakumock) does not send one. A
  generator treats it as a required field of unknown shape and rejects
  every folder response. Our generator now drops required names that an
  object does not declare (`xtask/src/codegen.rs`, `normalize_schema`).
- **`default: null` on nullable fields (2026-12-13).** `Folder.parent_id`
  and the create body's `parent_id` say `nullable: true, default: null`.
  JSON Schema tools (typify) reject a default that is not of the
  declared type before nullability is applied; the default adds nothing
  over nullable. We drop null defaults.
- **The project create body rejects a null parent (2026-12-13).**
  `CreateProject.parent_folder_id` is not nullable, so a top-level
  project must omit the field, while the move body
  (`MoveProjects.parent_folder_id`) uses `null` for the top level and
  folders accept `null` everywhere. One convention for "top level" would
  be easier to drive.
- **A project's and a folder's parent are read-only outside the move
  APIs (2026-12-13).** `Project.parent_folder_id` is `readOnly`, and
  `PUT /projects/{id}` and `PUT /folders/{id}` cannot change the parent:
  callers must notice the change and call `move-projects` /
  `move-folders` separately. Accepting the parent in `PUT` would make
  "update to the desired state" one call.
- **No way to read one service principal key (2026-12-13).** There is no
  `GET /service-principals/{id}/keys/{key_id}`; the provider pages
  through the key list to read one key.
- **The token endpoint is the only form-encoded operation
  (2026-12-13).** `issueServicePrincipalToken` takes
  `application/x-www-form-urlencoded` (RFC 7523), which every other
  operation does not. That is standard for OAuth, but a note in the spec
  would help generators that expect JSON throughout; ours skips the
  operation (the token exchange lives in `cmd/carina-sakura`).
- **Policy schemas make every field optional (2026-12-13).** `IamPolicy`,
  `IdPolicy` and `Principal` declare no `required` fields, so a binding
  without a role or a principal without an ID passes spec validation;
  only `role.type` is an enum (`preset`). The provider checks these
  itself. The role and principal-type vocabularies (`iam-roles`,
  `id-roles`, `user` / `group` / `service-principal`) are not tied to
  the policy schema either.
- **A policy cannot be removed, only emptied (2026-12-13).** Policies
  exist as long as their target and have no `DELETE`; whole-document
  `PUT` is the only write, so two tools that each grant one role
  overwrite each other. A per-binding add/remove operation (or an etag
  for optimistic concurrency) would let configurations own just their
  grants.
- **IDs are integers while other APIs use strings (2026-12-13).** IAM
  IDs are JSON integers, while `/cloud/1.1` resources and most other
  APIs return string IDs. The provider reports every ID as a string so
  that references between services look the same.
