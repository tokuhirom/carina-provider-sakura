# sakura.monitoring_suite.AlertRule

A Monitoring Suite alert rule: a PromQL query on a
[metric storage](monitoring_suite_metric_storage.md), with warning and
critical thresholds. It belongs to an
[alert project](monitoring_suite_alert_project.md).

## Example

```crn
let alerts = sakura.monitoring_suite.AlertProject {
  name = 'app-alerts'
}

let metrics = sakura.monitoring_suite.MetricStorage {
  name = 'app-metrics'
}

let cpu = sakura.monitoring_suite.AlertRule {
  project_id                 = alerts.project_id
  metrics_storage_id         = metrics.resource_id
  name                       = 'cpu'
  query                      = 'avg(cpu_usage)'
  enabled_warning            = true
  threshold_warning          = '>80'
  threshold_duration_warning = 300
  enabled_critical           = true
  threshold_critical         = '>90'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `project_id` | string | yes | | replace |
| `metrics_storage_id` | string | yes | | in place |
| `query` | string | yes | | in place |
| `name` | string | no | | in place |
| `format` | string | no | | in place |
| `template` | string | no | | in place |
| `enabled_warning` | bool | no | `false` | in place |
| `enabled_critical` | bool | no | `false` | in place |
| `threshold_warning` | string | no | | in place |
| `threshold_critical` | string | no | | in place |
| `threshold_duration_warning` | int | no | `0` | in place |
| `threshold_duration_critical` | int | no | `0` | in place |

- `query` is PromQL, up to 2048 characters.
- `threshold_warning` and `threshold_critical` compare the query's
  value, such as `>80`. A threshold is checked only while its
  `enabled_*` flag is `true`.
- `threshold_duration_*`: seconds the threshold must be exceeded before
  an alert opens.
- `format` and `template` shape the notification message.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `rule_id` | string | Rule UID assigned by SAKURA Cloud |
| `open` | bool | Whether an alert of the rule is open |

## Lifecycle

- **Update** sends every argument with `PUT`. Changing `project_id`
  replaces the rule.
- **Delete** removes the rule; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt a rule
  (names need not be unique): check the project for a new rule before
  applying again.

## Import

The identifier is `<project_id>/<rule UID>`:

```crn
import {
  to = sakura.monitoring_suite.AlertRule 'cpu'
  id = '113700000200/2f3e4d5c-6b7a-4891-8a2b-3c4d5e6f7a8b'
}

let cpu = sakura.monitoring_suite.AlertRule {
  project_id         = '113700000200'
  metrics_storage_id = '113700000100'
  query              = 'avg(cpu_usage)'
}
```
