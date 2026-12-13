# sakura.monitoring_suite.AlertNotificationRouting

A Monitoring Suite alert notification routing: sends the alerts of an
[alert project](monitoring_suite_alert_project.md) whose labels match to
a [notification target](monitoring_suite_alert_notification_target.md).

## Example

```crn
let alerts = sakura.monitoring_suite.AlertProject {
  name = 'app-alerts'
}

let ops = sakura.monitoring_suite.AlertNotificationTarget {
  project_id   = alerts.project_id
  service_type = 'SAKURA_SIMPLE_NOTICE'
}

let critical = sakura.monitoring_suite.AlertNotificationRouting {
  project_id              = alerts.project_id
  notification_target_id  = ops.notification_target_id
  match_labels            = [{ name = 'severity', value = 'critical' }]
  resend_interval_minutes = 60
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `project_id` | string | yes | | replace |
| `notification_target_id` | string | yes | | in place |
| `match_labels` | list(struct) | yes | | in place |
| `resend_interval_minutes` | int | no | | in place |

- `match_labels`: the labels (`name`, `value`) an alert must carry to be
  routed. `[]` routes every alert.
- `resend_interval_minutes`: minutes before an alert that is still open
  is sent again.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `routing_id` | string | Routing UID assigned by SAKURA Cloud |
| `order` | int | Position of the routing in the project |

## Lifecycle

- **Update** sends every argument with `PUT`. Changing `project_id`
  replaces the routing.
- **Delete** removes the routing; one that is already gone counts as
  deleted.
- The order of a project's routings is not managed: a new routing goes
  last. `order` reports its position.
- If the create request times out, the provider does not adopt a
  routing: check the project for a new routing before applying again.

## Import

The identifier is `<project_id>/<routing UID>`:

```crn
import {
  to = sakura.monitoring_suite.AlertNotificationRouting 'critical'
  id = '113700000200/2f3e4d5c-6b7a-4891-8a2b-3c4d5e6f7a8b'
}

let critical = sakura.monitoring_suite.AlertNotificationRouting {
  project_id             = '113700000200'
  notification_target_id = '3a4b5c6d-7e8f-4901-9a2b-3c4d5e6f7a8b'
  match_labels           = []
}
```
