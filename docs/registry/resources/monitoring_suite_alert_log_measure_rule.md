# sakura.monitoring_suite.AlertLogMeasureRule

A Monitoring Suite log measure rule: counts the logs of a
[log storage](monitoring_suite_log_storage.md) that match and writes the
count to a [metric storage](monitoring_suite_metric_storage.md), where
[alert rules](monitoring_suite_alert_rule.md) can query it. It belongs to
an [alert project](monitoring_suite_alert_project.md).

## Example

```crn
let alerts = sakura.monitoring_suite.AlertProject {
  name = 'app-alerts'
}

let logs = sakura.monitoring_suite.LogStorage {
  name = 'app-logs'
}

let metrics = sakura.monitoring_suite.MetricStorage {
  name = 'app-metrics'
}

let errors = sakura.monitoring_suite.AlertLogMeasureRule {
  project_id         = alerts.project_id
  log_storage_id     = logs.resource_id
  metrics_storage_id = metrics.resource_id
  name               = 'errors'
  matchers = [
    {
      type     = 'or'
      matchers = [
        { type = 'string', field = 'log_name', operator = 'like', value = '%error%', value_list = [] },
        { type = 'string', field = 'log_name', operator = 'like', value = '%fatal%', value_list = [] },
      ]
    },
  ]
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `project_id` | string | yes | | replace |
| `log_storage_id` | string | yes | | in place |
| `metrics_storage_id` | string | yes | | in place |
| `matchers` | list(map) | yes | | in place |
| `name` | string | no | | in place |
| `description` | string | no | | in place |
| `version` | string | no | `'v1'` | in place |

- `matchers`: the matchers a log must satisfy, written as maps in the
  API's own form (the `rule.query.matchers` of the log measure rule
  API). Each map has a `type`:
  - `string`, `number`, `boolean`, `enum`: compare a log field
    (`field`, `operator`, `value`; `string` and `number` also take
    `value_list`, used by the `multi-eq` operator).
  - `map-key-exists`, `map-key-value-matcher`, `map-value-string`,
    `map-value-number`: look into a map field by `key`.
  - `and`, `or`: combine the nested `matchers`.

  Write every field the API requires, even when it is empty (such as
  `value_list = []`), and write numbers the way the API returns them;
  otherwise the next plan shows a difference.
- `version`: the version of the rule format. Only `v1` exists.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `log_measure_rule_id` | string | Log measure rule UID assigned by SAKURA Cloud |

## Lifecycle

- **Update** sends every argument with `PUT`. Changing `project_id`
  replaces the rule.
- **Delete** removes the rule; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt a rule:
  check the project for a new log measure rule before applying again.

## Import

The identifier is `<project_id>/<log measure rule UID>`:

```crn
import {
  to = sakura.monitoring_suite.AlertLogMeasureRule 'errors'
  id = '113700000200/2f3e4d5c-6b7a-4891-8a2b-3c4d5e6f7a8b'
}

let errors = sakura.monitoring_suite.AlertLogMeasureRule {
  project_id         = '113700000200'
  log_storage_id     = '113700000101'
  metrics_storage_id = '113700000100'
  matchers = [
    { type = 'string', field = 'log_name', operator = 'like', value = '%error%', value_list = [] },
  ]
}
```
