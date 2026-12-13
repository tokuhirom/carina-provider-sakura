# sakura.monitoring_suite.TraceStorage

A Monitoring Suite trace storage: where traces are kept, and for how
long.

## Example

```crn
let traces = sakura.monitoring_suite.TraceStorage {
  name                  = 'app-traces'
  retention_period_days = 14
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `classification` | string | no | `'shared'` | replaces the storage |
| `kms_key_id` | string | no | | replaces the storage |
| `service_principal_id` | string | no | | in place |
| `retention_period_days` | int | no | `31` | in place |

- `name`: up to 64 characters.
- `classification`: `shared` or `dedicated`. A dedicated storage can
  be encrypted with a [KMS key](kms_key.md) (`kms_key_id`), which the
  [service principal](iam_service_principal.md) in
  `service_principal_id` reads.
- `retention_period_days`: days traces are kept, 1 to 730.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_id` | string | Resource ID assigned by SAKURA Cloud; routings refer to it |
| `ingester_address` | string | Address that telemetry is sent to |
| `ingester_insecure` | bool | Whether the ingester accepts plain connections |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Create** creates the storage, then sets `retention_period_days`
  when it differs from the API's default.
- **Update** changes `name` and `service_principal_id` in place, and
  `retention_period_days` with the API's set-expire call.
- **Delete** removes the storage and what it holds; one that is already
  gone counts as deleted.
- If the create request times out, the provider does not adopt a
  storage (names need not be unique): check for a new storage before
  applying again.

## Import

The identifier is the storage's resource ID:

```crn
import {
  to = sakura.monitoring_suite.TraceStorage 'app'
  id = '113700000100'
}

let traces = sakura.monitoring_suite.TraceStorage {
  name = 'app-traces'
}
```
