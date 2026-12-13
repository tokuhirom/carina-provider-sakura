# Feedback for SAKURA Cloud: KMS and Secret Manager

Part of the [SAKURA Cloud feedback](README.md). Proposals give the
problem, its impact on infrastructure as code and the suggested change;
observations are the dated log (JST) behind them.

## Proposals

Cross-cutting proposals that also apply here: [One documented endpoint per API](README.md#12-one-documented-endpoint-per-api), [Single-item reads](README.md#14-single-item-reads), [Valid, consistent schemas](README.md#19-valid-consistent-schemas).

### 3. Create-only writes for secrets

**Problem.** `POST /secretmanager/vaults/{vault_resource_id}/secrets`
both creates a secret and writes a new version of an existing one.

**Impact on IaC.** A tool cannot create a secret without risking
overwriting someone else's; it must list the vault first, which races
with other writers.

**Proposal.** Support `If-None-Match: *` (fail with 409 when the name
exists) and `If-Match: <version>` on that operation, or a separate
create endpoint.

### 11. Configurable or documented KMS destruction

**Problem.** KMS keys are deleted through `schedule-destruction` with
`PendingDays` 7 to 90 and then sit in `pending_destruction`. The spec
does not say whether a scheduled key can be restored, rescheduled or is
listed after destruction.

**Impact on IaC.** Tools cannot reliably treat a key as deleted, or
recreate one with the same name.

**Proposal.** Document the states and transitions (restore, reschedule,
visibility after destruction), and expose restore as an operation.

## Observations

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
