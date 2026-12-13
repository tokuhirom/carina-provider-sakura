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

## SimpleMQ queues (`/commonserviceitem`)

- **Create cannot set the queue settings (2026-12-13).**
  `CreateQueueRequest` takes only `Name`, `Description`, `Tags` and
  `Icon`; `VisibilityTimeoutSeconds` and `ExpireSeconds` can only be set
  by a following `PUT` (`ConfigQueueRequest`). IaC needs two requests,
  and has to record a queue whose second request failed. Accepting
  `Settings` on create would make it one atomic step.
- **The defaults are not stated (2026-12-13).** The spec gives `30` and
  `345600` only as `example` values of `VisibilityTimeoutSeconds` and
  `ExpireSeconds`. The provider uses them as defaults because sakumock
  does; a `default` keyword would make that authoritative.
- **The list filter cannot be expressed in OpenAPI (2026-12-13).**
  `listQueues` says to call `/commonserviceitem?{"Filter":{"Provider.Class":"simplemq"}}`,
  a bare JSON query string with no parameter name. Without it the list
  can include other services' common service items, which do not match
  the `CommonServiceItem` schema. Generated clients cannot send it;
  sacloud-sdk-go patches its generated code
  (`api/simplemq/patch/01_list_filter.patch`) and this provider hand-writes
  the request. A named query parameter, or a `/simplemq/queues` path,
  would fix both.
- **`PUT` semantics for omitted fields are not stated (2026-12-13).**
  `ConfigQueueRequest` marks only `Settings` as required. The spec does
  not say whether an omitted `Description` or `Tags` keeps or clears the
  current value. sakumock clears them; the provider always sends
  `Description` (empty to clear) but can only omit an empty `Tags` list
  because the generated type skips empty arrays.
- **`ID` is `oneOf: [string, integer]` (2026-12-13).**
  `CommonServiceItem.ID` may be either type, while the path parameter is a
  string. One type would remove a union from every client.
- **Another error format (2026-12-13).** The `/cloud/1.1` APIs answer with
  `is_fatal`, `serial`, `status`, `error_code` and `error_msg`, unlike the
  RFC 7807 bodies of Security Control. Clients need both decoders.

## KMS and Secret Manager

- **Which zone serves these APIs is unclear (2026-12-13).** The KMS and
  Secret Manager specs list five servers, one per zone, with `is1a`
  first. sacloud-sdk-go (`api/kms/client.go`, `api/secretmanager/client.go`)
  and terraform-provider-sakura use `tk1a`, and neither takes a zone. The
  docs do not say whether keys and vaults are per zone or global. The
  provider follows the SDK; a single documented endpoint, or a statement
  that the resources are global, would settle it.
- **Fields are titled in Japanese (2026-12-13).** Properties carry
  `title: 名前`, `title: 鍵の状態` and so on. JSON Schema generators use
  `title` to name types, so generated code gets Japanese identifiers
  (`名前`, `Kms鍵id`). This repository's generator drops non-ASCII titles.
  English titles, with Japanese in `description`, would avoid it.
- **`CreateVault.ID` is optional (2026-12-13).** The create response marks
  only `KmsKeyID` and `Name` as required, so a client cannot rely on
  getting the new vault's ID back. The provider treats a missing ID as an
  error that asks the user to import the vault.
- **Keys cannot be deleted directly (2026-12-13).** Deleting means
  `schedule-destruction` with `PendingDays` 7 to 90, after which the key
  sits in `pending_destruction`. This is a sound safety net, but the spec
  does not say whether a scheduled key can be scheduled again, restored
  (through `status`?) or listed after destruction, which IaC needs to
  know to treat "deleted" consistently.

- **Creating a secret on an existing name adds a version (2026-12-13).**
  `POST /secretmanager/vaults/{vault_resource_id}/secrets` in
  `openapi/secretmanager-api.json` is both "create" and "write a new
  version", and secrets have no ID of their own, only a name in the vault.
  A declarative tool cannot tell "create" from "overwrite someone else's
  secret" without listing the vault first, which races with other
  writers. A create-only flag (or `If-None-Match: *`) would make this
  safe. The provider lists first and refuses existing names.
- **Secret listing pages by `Count`/`From` only (2026-12-13).** Finding
  one secret by name means walking the vault's list; a
  `GET .../secrets/{name}` that returns metadata without unveiling the
  value would make reads cheap.

## Simple Notification (`/commonserviceitem`)

- **A read-only field is required in requests (2026-12-13).**
  `CommonServiceItemRoutingSettings` in
  `openapi/simple-notification-api.yaml` lists `PriorityRank` under
  `required` and marks it `readOnly: true`, and the same schema is used
  in `POST` and `PUT` bodies. Generated clients then make every caller
  send a rank: this provider's typify types do, and the Terraform
  provider sends `1` through its Go client. Either the request schemas should not
  require it, or the docs should say what a sent rank does.
- **`Settings` is an undiscriminated `oneOf` (2026-12-13).** The three
  settings shapes are told apart only by their required fields, while
  `Provider.Class` on the item says which one applies. A discriminator,
  or one request/response schema per class, would give clearer errors.
- **`Icon` is required in `POST` and `PUT` (2026-12-13).** A client
  that does not manage icons has to send `Icon: null`, which clears an
  icon set in the control panel. Making it optional on `PUT` (keep when
  omitted) would let tools leave it alone.
- **The list filter lives in the description again (2026-12-13).** As
  for SimpleMQ, `?{"Filter":{"Provider.Class":"saknoticegroup"}}` is
  documented only in prose.

## EventBus (`/commonserviceitem`)

- **`StartsAt` changes type between request and response
  (2026-12-13).** `ScheduleSettings.StartsAt` in
  `openapi/eventbus-api.yaml` is `oneOf: [integer, string]`, and the
  description says requests must send an integer while responses return
  a string. One type (an integer, or an RFC 3339 string) in both
  directions would avoid per-client conversions.
- **`Parameters` is JSON inside a string (2026-12-13).**
  `ProcessConfigurationSettings.Parameters` holds a JSON document as a
  string, and its keys per destination (`group_id`/`message`,
  `queue_name`/`content`, `action`/`resource_id`) appear only in the
  description and the Terraform docs. A per-destination object schema
  would document and validate them.
- **`set-secret` takes API keys only (2026-12-13).** `SetSecretRequest`
  accepts `SacloudAPISecret` (access token and secret) or a SimpleMQ API
  key. Organisations that use service principal keys everywhere have no
  way to give EventBus one.
- **Credentials cannot be unset or read (2026-12-13).** There is no
  call to clear a process configuration's secret, or to tell whether one
  is set, so a declarative tool cannot converge "no credentials".
- **`PUT` with empty `Tags` (2026-12-13).** The update request marks
  `Tags` optional, and generated clients omit an empty list, so whether
  omitting `Tags` keeps or clears them matters. The spec does not say;
  the provider always sends the list (`[]` to clear).

## IAM (`/cloud/api/iam/1.0`)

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

## sakumock coverage

- **The SimpleMQ control plane accepts only HTTP Basic (2026-12-13).**
  sakumock v0.17.0 wraps every `/commonserviceitem` route in
  `basicAuthMiddleware` (`simplemq/route.go`), which answers `401` to
  `Authorization: Bearer ...`. A client that authenticates with a
  service principal key sends a bearer token, so it cannot use sakumock's
  SimpleMQ control plane as it is; the Security Control mock checks no
  credentials at all. This repository's end-to-end test rewrites the
  header in a proxy. Accepting any non-empty bearer token, as the
  data plane does, would let service-principal clients test unchanged.

- **sacloud-sdk-go has specs that sakumock does not serve (2026-12-13).**
  sacloud-sdk-go v0.9.0 vendors OpenAPI documents for NoSQL
  (`api/nosql/openapi`) and dedicated storage (`api/dedicated-storage`),
  which have no sakumock service. Resources for them could only be
  tested against hand-written fakes.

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

## sacloud-sdk-go

- **No `current` file means no profile, not `default` (2026-12-13).**
  The profile guide says the default profile name is `default`, but
  sacloud-sdk-go v0.9.1 (`common/saclient/parameter.go`,
  `populateProfileName`) loads a profile only when a flag,
  `SAKURA_PROFILE`, a Terraform attribute or a `current` file names one.
  A user with only `~/.config/sakura/default/config.yaml` gets no
  credentials. `carina-sakura` works around it by setting
  `SAKURA_PROFILE=default` for the SDK when `default` exists and nothing
  else selects a profile.
