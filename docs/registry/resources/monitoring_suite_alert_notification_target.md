# sakura.monitoring_suite.AlertNotificationTarget

A Monitoring Suite alert notification target: where the alerts of an
[alert project](monitoring_suite_alert_project.md) are sent.
[Notification routings](monitoring_suite_alert_notification_routing.md)
choose which alerts go to it.

## Example

```crn
let alerts = sakura.monitoring_suite.AlertProject {
  name = 'app-alerts'
}

let ops = sakura.monitoring_suite.AlertNotificationTarget {
  project_id   = alerts.project_id
  service_type = 'SAKURA_SIMPLE_NOTICE'
  url          = 'https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1/commonserviceitem/113700000300'
  description  = 'Ops team'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `project_id` | string | yes | | replace |
| `service_type` | string | yes | | in place |
| `url` | string | no | | in place |
| `description` | string | no | | in place |

- `service_type`: `SAKURA_SIMPLE_NOTICE` (Simple Notification) or
  `SAKURA_EVENT_BUS` (EventBus).
- `url`: the receiver, up to 2048 characters.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `notification_target_id` | string | Notification target UID assigned by SAKURA Cloud; routings take it |

## Lifecycle

- **Update** sends every argument with `PUT`. Changing `project_id`
  replaces the target.
- **Delete** removes the target; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt a
  target: check the project for a new notification target before
  applying again.

## Import

The identifier is `<project_id>/<notification target UID>`:

```crn
import {
  to = sakura.monitoring_suite.AlertNotificationTarget 'ops'
  id = '113700000200/2f3e4d5c-6b7a-4891-8a2b-3c4d5e6f7a8b'
}

let ops = sakura.monitoring_suite.AlertNotificationTarget {
  project_id   = '113700000200'
  service_type = 'SAKURA_SIMPLE_NOTICE'
}
```
