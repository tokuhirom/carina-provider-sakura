# sakura.monitoring_suite.MetricStorage

A Monitoring Suite metric storage: where metrics are kept.
[Metric routings](monitoring_suite_metric_routing.md) send metrics to it.

## Example

```crn
let metrics = sakura.monitoring_suite.MetricStorage {
  name = 'app-metrics'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `is_system` | bool | no | `false` | replaces the storage |

- `name`: up to 64 characters.
- `is_system`: whether the storage holds SAKURA Cloud's own metrics.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_id` | string | Resource ID assigned by SAKURA Cloud; routings refer to it |
| `endpoint_address` | string | Address that metrics are written to and queried at |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** changes `name` in place.
- **Delete** removes the storage and what it holds; one that is already
  gone counts as deleted.
- If the create request times out, the provider does not adopt a
  storage (names need not be unique): check for a new storage before
  applying again.

## Import

The identifier is the storage's resource ID:

```crn
import {
  to = sakura.monitoring_suite.MetricStorage 'app'
  id = '113700000100'
}

let metrics = sakura.monitoring_suite.MetricStorage {
  name = 'app-metrics'
}
```
