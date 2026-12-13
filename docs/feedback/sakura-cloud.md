# Feedback for SAKURA Cloud: documentation and API specs for IaC

Observed while building this provider. Spec references are to the portal
OpenAPI documents (<https://manual.sakura.ad.jp/api/cloud/portal/>) as
vendored here or by `sacloud/sakumock` (which stores them as published).
Entries are dated (JST).

## Distribution of the specifications

- **No versioned source or changelog (2026-12-13).** Specs are only
  available as files on the portal. There is no repository, version tag or
  changelog, so tooling cannot pin a spec revision or see what changed.
  sakumock and this repository each keep their own copies.
- **Mixed OpenAPI versions (2026-12-13).** Of the 18 portal documents
  sakumock ships, 11 are OpenAPI 3.0.x and 7 are 3.1.0 (Security Control,
  SimpleMQ, EventBus, Networking Suite, SEG, ...). Generators often support
  only one of them (for example Rust's `progenitor` reads 3.0 only), which
  shaped ADR 0003.
- **The IaaS API has no OpenAPI document (2026-12-13).** Servers, disks,
  switches and other core resources are defined only by a Go DSL inside
  sacloud-sdk-go (`api/iaas/internal/define`). Non-Go IaC tools must
  hand-write them.

## Authentication

- **Specs do not describe service principal authentication (2026-12-13).**
  Security Control declares only `securitySchemes.BasicAuth`
  (`security: [BasicAuth]`), yet every API that accepts API keys also
  accepts service principal bearer tokens. Generated clients and readers
  of the spec cannot know this. Declaring a bearer scheme (or an OAuth2
  `clientCredentials`/JWT-bearer flow) next to Basic in every spec would
  fix it.
- **The token exchange is documented only in prose (2026-12-13).** The
  RFC 7523 flow is described in the description of
  `POST /service-principals/oauth2/token` in the IAM spec. Details differ
  from the official Go SDK (`sacloud-sdk-go/common/saclient/rfc7523.go`):

  | | IAM spec description | sacloud-sdk-go |
  | - | - | - |
  | `exp` | iat + 5 min | iat + 10 min |
  | `nbf` | not mentioned | iat − 60 s |
  | Token lifetime field | `token_expired_at` required, `expires_in` optional | uses `expires_in`; comments that `token_expired_at` "is non-standard but it seems the server returns" it |

  A short normative page (claims, limits, clock skew, which lifetime field
  to trust, token reuse across APIs and zones) would remove guesswork.

## Resource lifecycle semantics (Security Control)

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

## Error responses

- **`title` and `detail` are swapped relative to RFC 7807 (2026-12-13).**
  In Security Control errors, `detail` is a fixed enum value per status
  (`invalid`, `not_found`, `conflict`, ...) and the occurrence-specific
  reason is in `title`. RFC 7807 uses `title` for the problem type summary
  and `detail` for the occurrence. Tools that display `detail` show only
  `invalid`.
- **`status` is a `number` with an enum (2026-12-13).** Error schemas such
  as `BadRequest.status` are `type: number, enum: [400]`, so generators
  produce floating-point fields. `type: integer` would match HTTP.

## Pagination

- **Token pagination rules are strict but under-specified (2026-12-13).**
  List operations take `page_size`, `next` and `prev`; `next` and `prev`
  together, or a token replayed with a different `page_size`, are `400`.
  The maximum `page_size` (100 in sakumock) is not stated in the spec.

## sacloud/guide (profile spec)

- **Typos and a key-name mismatch in the profile spec (2026-12-13).**
  `profile/README.md` in <https://github.com/sacloud/guide> writes
  `~/config/sakura/current` (missing the leading dot of `.config`) and
  "profila-name". The v0 table names the key `ServicePrincipalKeyKID`,
  while the v0 example `profile/v0.json` uses
  `ServicePrincipalKeyID`.
- **Profile selection precedence is not specified (2026-12-13).** The
  guide defines where profiles live and the `current` file, but not how
  `SAKURA_PROFILE`, a tool flag or a tool attribute rank against
  `current`. We followed sacloud-sdk-go `common/saclient` (flag >
  `SAKURA_PROFILE` > tool attribute > `current` > `default`); stating
  this in the guide would keep third-party tools consistent.
