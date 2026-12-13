# sakura.monitoring_suite.AlertProject

A Monitoring Suite alert project. It holds
[alert rules](monitoring_suite_alert_rule.md),
[log measure rules](monitoring_suite_alert_log_measure_rule.md),
[notification targets](monitoring_suite_alert_notification_target.md) and
[notification routings](monitoring_suite_alert_notification_routing.md).

## Example

```crn
let alerts = sakura.monitoring_suite.AlertProject {
  name        = 'app-alerts'
  description = 'Alerts for the app'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `project_id` | string | Project ID assigned by SAKURA Cloud; the rules, targets and routings of the project take it |
| `resource_id` | string | Resource ID of the project |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** changes the name and description in place.
- **Delete** removes the project; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt a
  project (names need not be unique): check for a new project before
  applying again.

## Import

The identifier is the project ID:

```crn
import {
  to = sakura.monitoring_suite.AlertProject 'alerts'
  id = '113700000200'
}

let alerts = sakura.monitoring_suite.AlertProject {
  name = 'app-alerts'
}
```
