# Feedback for SAKURA Cloud: Security Control (`/securitycontrol/1.0`)

Part of the [SAKURA Cloud feedback](README.md). Proposals give the
problem, its impact on infrastructure as code and the suggested change;
observations are the dated log (JST) behind them.

## Proposals

### 10. Explicit delete semantics and 404s

**Problem.** Security Control's `/activation` has no `DELETE`;
`DELETE /automated_actions/{actionId}` declares no 404; evaluation rules
are a fixed set that can only be read and updated.

**Impact on IaC.** Tools model destroy as "turn off" and cannot tell
"already gone" from "deleted now", which drift handling needs.

**Proposal.** Declare 404 on every item operation, and either add
`DELETE /activation` or state in the spec that an activation is
permanent and `isActive: false` is its "deleted" state. State that
evaluation rules are predefined.

### 17. Canonical forms for "all"

**Problem.** In Security Control evaluation targets, "unspecified or
empty array" both mean all zones / sites.

**Impact on IaC.** Two encodings of one state cause spurious diffs.

**Proposal.** Return one canonical form on read (always omit, or always
list) and document it.

## Observations

### Resource lifecycle semantics (Security Control)

- **Activation cannot be deleted (2026-12-13).** `/activation` has `POST`
  (409 on the second call), `GET` and `PUT`, but no `DELETE`. IaC has to
  model destroy as "turn off" (`isActive: false`). The spec could state the
  intended lifecycle explicitly.
- **Evaluation rules are a fixed set (2026-12-13).** They can only be read
  and updated (`GET`/`PUT /evaluation_rules/{id}`); IaC must "adopt" them
  rather than create them. Worth stating in the spec.
- **Deleting an automated action declares no 404 (2026-12-13).** `DELETE
  /automated_actions/{actionId}` lists only 204, 401, 403 and 429. A client
  cannot tell "deleted now" from "already gone" or "never existed", which
  IaC needs for drift handling. (sakumock answers 204 for unknown IDs,
  following the spec.)
- **Two encodings mean "all zones" / "all sites" (2026-12-13).**
  `EvaluationRuleParameters.ZonedEvaluationTarget.zones` and
  `ObjectStorageEvaluationTarget.sites`: "unspecified or empty array means
  all". IaC diffing needs a single canonical form; the API should state
  which one it returns on read.
- **Zone in a project-scoped endpoint (2026-12-13).** The Security Control
  server URL is
  `https://secure.sakura.ad.jp/cloud/zone/is1a/api/securitycontrol/1.0/`.
  It is not documented whether other zones are valid or whether the
  activation is per project or per zone.

- **No idempotency key for creates (2026-12-13).** `POST
  /automated_actions` has no client token or `Idempotency-Key`. When a
  create times out, a client cannot tell whether the action exists, and
  names are not unique, so retrying can register duplicates against the
  `automatedActionLimit`. The provider can only list actions and adopt
  an exact match. An idempotency key (or unique names) would make this
  safe.
- **Rule parameters depend on the rule, but only via an untagged union
  (2026-12-13).** `EvaluationRule.rule` is a `oneOf` of 14 schemas
  distinguished only by a one-value `evaluationRuleId` enum, with no
  `discriminator`. `addon-threat-detections` and
  `addon-vulnerability-detections` take no `parameter` at all, which is
  visible only by reading each member. A `discriminator` mapping, and a
  sentence per rule saying which parameters apply, would let generators
  and users get this right without trial and error.
- **The rules' IAM requirements are only discoverable at runtime
  (2026-12-13).** `iamRolesRequired` is returned by `GET`, but the spec
  and docs do not list the roles per rule, so a user cannot prepare the
  service principal before applying.

- **Automated action conditions are documented only in the control
  panel manual (2026-12-13).** `AutomatedActionInput.executionCondition`
  says only "CEL". The variables (`event.evaluationResult.status`,
  `.severity`, `.evaluation_rule_id`) and their values are listed in the
  control panel manual
  (<https://manual.sakura.ad.jp/cloud/controlpanel/eventlog/security-control.html>),
  not in the API spec, and the full list of severities is not given. A
  schema of the evaluated event in the spec would let tools check
  conditions before they are sent.
- **Workflow arguments are JSON inside a string (2026-12-13).**
  `SakuraWorkflows.args` is `type: string` holding a JSON document. IaC
  has to encode it and compare it semantically to avoid diffs from
  spacing or key order. An object-typed field would avoid both.

### Error responses

- **`title` and `detail` are swapped relative to RFC 7807 (2026-12-13).**
  In Security Control errors, `detail` is a fixed enum value per status
  (`invalid`, `not_found`, `conflict`, ...) and the occurrence-specific
  reason is in `title`. RFC 7807 uses `title` for the problem type summary
  and `detail` for the occurrence. Tools that display `detail` show only
  `invalid`.
- **`status` is a `number` with an enum (2026-12-13).** Error schemas such
  as `BadRequest.status` are `type: number, enum: [400]`, so generators
  produce floating-point fields. `type: integer` would match HTTP.

### Pagination

- **Token pagination rules are strict but under-specified (2026-12-13).**
  List operations take `page_size`, `next` and `prev`; `next` and `prev`
  together, or a token replayed with a different `page_size`, are `400`.
  The maximum `page_size` (100 in sakumock) is not stated in the spec.
