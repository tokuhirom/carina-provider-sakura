# Feedback for SAKURA Cloud: APIs and specs for IaC

Observations and proposals from building this provider, written so the
maintainer can relay them upstream. This file holds the index and the
issues that cut across APIs; each API has its own file:

| File | Covers |
| ---- | ------ |
| [security-control.md](security-control.md) | Security Control |
| [simple-mq.md](simple-mq.md) | SimpleMQ queues |
| [kms-secret-manager.md](kms-secret-manager.md) | KMS and Secret Manager |
| [simple-notification.md](simple-notification.md) | Simple Notification |
| [eventbus.md](eventbus.md) | EventBus |
| [iam.md](iam.md) | IAM |
| [tooling.md](tooling.md) | sakumock, sacloud/guide, sacloud-sdk-go |

Each file has two parts:

- **Proposals**: concrete changes, each with the problem, its impact on
  infrastructure as code, and the suggested API or spec change. Ready to
  relay as they are.
- **Observations**: the dated log (JST) they come from, with spec
  references. Spec references are to the portal OpenAPI documents
  (<https://manual.sakura.ad.jp/api/cloud/portal/>) as vendored under
  `openapi/` (from sacloud/sakumock v0.17.0).

Add an observation when you hit something, and a proposal once the fix
is clear. Put it in the API's file, or here when it affects several APIs.

Priorities: **P1** makes declarative management unsafe or impossible;
**P2** forces workarounds, extra requests or spurious diffs; **P3** is
specification hygiene that breaks code generators.

## All proposals

| # | Proposal | API | Priority |
| - | -------- | --- | -------- |
| 1 | [Declare service principal (bearer) authentication in every spec](#1-declare-service-principal-bearer-authentication-in-every-spec) | all | P1 |
| 2 | [Idempotent creates](#2-idempotent-creates) | Security Control, `/commonserviceitem`, IAM | P1 |
| 3 | [Create-only writes for secrets](kms-secret-manager.md#3-create-only-writes-for-secrets) | Secret Manager | P1 |
| 4 | [Per-binding writes, or concurrency control, for IAM policies](iam.md#4-per-binding-writes-or-concurrency-control-for-iam-policies) | IAM | P1 |
| 5 | [Service principal credentials for EventBus](eventbus.md#5-service-principal-credentials-for-eventbus) | EventBus | P1 |
| 6 | [Readable, clearable write-only credentials](eventbus.md#6-readable-clearable-write-only-credentials) | EventBus | P2 |
| 7 | [Full resource state in create requests](#7-full-resource-state-in-create-requests) | SimpleMQ, IAM | P2 |
| 8 | [Defined `PUT` semantics for omitted fields](#8-defined-put-semantics-for-omitted-fields) | `/commonserviceitem` | P2 |
| 9 | [Do not require read-only or unmanaged fields in requests](simple-notification.md#9-do-not-require-read-only-or-unmanaged-fields-in-requests) | Simple Notification | P2 |
| 10 | [Explicit delete semantics and 404s](security-control.md#10-explicit-delete-semantics-and-404s) | Security Control, KMS | P2 |
| 11 | [Configurable or documented KMS destruction](kms-secret-manager.md#11-configurable-or-documented-kms-destruction) | KMS | P2 |
| 12 | [One documented endpoint per API](#12-one-documented-endpoint-per-api) | Security Control, KMS, Secret Manager, `/cloud/1.1` | P2 |
| 13 | [Filters as real query parameters](#13-filters-as-real-query-parameters) | `/commonserviceitem` | P2 |
| 14 | [Single-item reads](#14-single-item-reads) | IAM, Secret Manager | P2 |
| 15 | [Structured fields instead of JSON in strings](#15-structured-fields-instead-of-json-in-strings) | EventBus, Security Control | P2 |
| 16 | [One type per field, in both directions](#16-one-type-per-field-in-both-directions) | EventBus, `/commonserviceitem`, IAM | P2 |
| 17 | [Canonical forms for "all"](security-control.md#17-canonical-forms-for-all) | Security Control | P2 |
| 18 | [Discriminated unions](#18-discriminated-unions) | Security Control, Simple Notification | P3 |
| 19 | [Valid, consistent schemas](#19-valid-consistent-schemas) | IAM, KMS, Secret Manager, errors | P3 |
| 20 | [A versioned, single-version spec distribution](#20-a-versioned-single-version-spec-distribution) | all | P3 |
| 21 | [Bearer tokens in sakumock](tooling.md#21-bearer-tokens-in-sakumock) | sakumock | P3 |

## Cross-cutting proposals

### 1. Declare service principal (bearer) authentication in every spec

**Problem.** Every API accepts service principal tokens, but the specs
declare only `BasicAuth` (for example `security: [BasicAuth]` in the
Security Control spec). The RFC 7523 token exchange is described only in
the prose of `POST /service-principals/oauth2/token` (IAM), and its
claims differ from sacloud-sdk-go (`exp` 5 vs 10 minutes, `nbf`, which
lifetime field to trust).

**Impact on IaC.** Generated clients only support API keys, and every
tool reverse-engineers the token flow from the Go SDK.

**Proposal.** Add a bearer (or OAuth2 JWT-bearer) security scheme next to
`BasicAuth` in every document, and publish a short normative page for the
token exchange: required claims, allowed lifetimes and clock skew, which
response field gives the lifetime, and whether one token works across
APIs and zones.

### 2. Idempotent creates

**Problem.** Creates take no client token: `POST /automated_actions`,
`POST /commonserviceitem` (queues, notification destinations, groups,
routings, EventBus items), and IAM `POST /folders`, `/groups`,
`/service-principals`, `/service-principals/{id}/keys/upload-key`. Names
are not unique.

**Impact on IaC.** When a create times out, the tool cannot tell whether
the resource exists. Retrying can create duplicates (and count them
against limits such as `automatedActionLimit`). This provider lists and
adopts exactly one match, and gives up otherwise; for uploaded keys it
cannot even do that.

**Proposal.** Accept an `Idempotency-Key` header (or a client token
field) on every create, returning the original result for a repeated
key for at least 24 hours.

### 7. Full resource state in create requests

**Problem.** SimpleMQ `CreateQueueRequest` cannot carry
`VisibilityTimeoutSeconds` and `ExpireSeconds`; a second `PUT` sets
them. IAM `PUT /projects/{id}` and `PUT /folders/{id}` cannot change the
parent: `move-projects` / `move-folders` must be called separately, and
`Project.parent_folder_id` is `readOnly`.

**Impact on IaC.** Creating or updating to a desired state takes several
requests, and a failure between them leaves a half-configured resource
that the tool must record and repair.

**Proposal.** Accept `Settings` on queue create, and accept
`parent_folder_id` / `parent_id` in the project and folder `PUT`
bodies. State defaults with the `default` keyword (the queue defaults
`30` and `345600` are only `example`s today).

### 8. Defined `PUT` semantics for omitted fields

**Problem.** `/commonserviceitem` `PUT` bodies (SimpleMQ, Simple
Notification, EventBus) mark `Description`, `Tags` and `Icon` optional
without saying whether omitting them keeps or clears the current value.
sakumock clears them.

**Impact on IaC.** Tools must always send every field, and generated
clients that omit empty arrays cannot clear tags.

**Proposal.** Document `PUT` as full replacement (omitted = cleared) or
add `PATCH` with merge semantics, and say which applies in each
operation's description.

### 12. One documented endpoint per API

**Problem.** Security Control is served under `/cloud/zone/is1a/...`
with no word on other zones. KMS and Secret Manager list five zone
servers with `is1a` first, while sacloud-sdk-go and Terraform use
`tk1a`. Whether keys, vaults and the activation are per zone or global
is not documented. IAM has no zone at all.

**Impact on IaC.** A tool that picks the first server sees different
resources from the official tools.

**Proposal.** For each API, document one canonical endpoint and whether
its resources are global or per zone; list only valid servers.

### 13. Filters as real query parameters

**Problem.** Listing SimpleMQ queues, notification items and EventBus
items needs `/commonserviceitem?{"Filter":{"Provider.Class":"..."}}`, a
bare JSON query string documented only in prose. Without it the list
mixes other services' items, which fail the response schema.

**Impact on IaC.** Generated clients cannot send it (sacloud-sdk-go
patches its generated code; this provider hand-writes the request).

**Proposal.** Add a named parameter (`?provider_class=simplemq`) or
per-service paths (`/simplemq/queues`).

### 14. Single-item reads

**Problem.** There is no `GET /service-principals/{id}/keys/{key_id}`
(IAM), and no `GET .../secrets/{name}` returning a secret's metadata
without its value (Secret Manager).

**Impact on IaC.** Every refresh pages through whole lists.

**Proposal.** Add those item reads.

### 15. Structured fields instead of JSON in strings

**Problem.** EventBus `ProcessConfigurationSettings.Parameters` and
Security Control `SakuraWorkflows.args` hold JSON documents in strings.
EventBus parameter keys per destination are documented only in prose.
Automated action conditions are "CEL" with the variables listed only in
the control panel manual.

**Impact on IaC.** Tools must compare JSON semantically to avoid diffs
from spacing or key order, and cannot validate parameters or conditions
before sending them.

**Proposal.** Use object-typed fields with a schema per destination, and
publish the schema of the event a CEL condition is evaluated against.

### 16. One type per field, in both directions

**Problem.** EventBus `ScheduleSettings.StartsAt` is an integer in
requests and a string in responses. `CommonServiceItem.ID` is
`oneOf: [string, integer]`. IAM IDs are integers while other APIs use
strings.

**Impact on IaC.** Per-field conversions, and references between
services look different.

**Proposal.** One type per field in both directions; string IDs
everywhere (or integers everywhere).

### 18. Discriminated unions

**Problem.** `EvaluationRule.rule` is a `oneOf` of 14 schemas told apart
only by a one-value enum; Simple Notification `Settings` is an
undiscriminated `oneOf` while `Provider.Class` says which applies.

**Impact on IaC.** Unclear validation errors, and generators produce
untagged enums.

**Proposal.** Add `discriminator` mappings, and one sentence per rule on
which parameters apply.

### 19. Valid, consistent schemas

**Problem.** IAM `Folder` requires an undeclared `type` property;
`default: null` on nullable fields fails JSON Schema tools; IAM policy
schemas declare no required fields; KMS / Secret Manager titles are in
Japanese (generators turn them into identifiers); `CreateVault.ID` is
optional; error `status` is `type: number`; RFC 7807 `title` and
`detail` are swapped in Security Control; `/cloud/1.1` uses a second
error format; the maximum `page_size` is not stated; the project create
body rejects `parent_folder_id: null` while the move body uses `null`
for "top level".

**Impact on IaC.** Each generator needs local patches (this repository's
`xtask/src/codegen.rs` carries several) and responses can fail
validation.

**Proposal.** Lint the specs (for example with Spectral and a JSON
Schema validator) in CI before publishing; use English `title`s;
`type: integer` for status codes; RFC 7807 field meanings; one error
format; one "top level" convention.

### 20. A versioned, single-version spec distribution

**Problem.** Specs are published as portal files with no repository,
version or changelog; 11 documents are OpenAPI 3.0 and 7 are 3.1; the
IaaS API (servers, disks, switches) has no OpenAPI document at all.

**Impact on IaC.** Tools cannot pin or diff a spec revision, need
generators for two OpenAPI versions, and must hand-write the core IaaS
resources.

**Proposal.** Publish the specs in a versioned repository with a
changelog, in one OpenAPI version, and publish an OpenAPI document for
the IaaS API.

## Observations

### Distribution of the specifications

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

### Authentication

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
