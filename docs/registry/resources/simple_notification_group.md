# sakura.simple_notification.Group

A Simple Notification (シンプル通知) group: the
[destinations](simple_notification_destination.md) a notification is
sent to. Services notify a group, for example a Security Control
[automated action](security_control_automated_action.md) through its
`notification_group_id`.

The Terraform provider calls this resource
`sakura_simple_notification_group`.

## Example

```crn
let ops_mail = sakura.simple_notification.Destination {
  name  = 'ops mail'
  type  = email
  value = 'ops@example.com'
}

let ops = sakura.simple_notification.Group {
  name         = 'ops'
  description  = 'On-call team'
  destinations = [ops_mail.destination_id]
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `destinations` | list of string | yes | | in place |
| `description` | string | no | | in place |
| `tags` | list of string | no | | in place |

- `destinations`: IDs of the destinations in the group (12 digits each).
- Names do not have to be unique.

Removing `description` or `tags` from the configuration clears them.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `group_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Delete** removes the group. A group that is already gone counts as
  deleted.
- If the create request times out, the provider adopts the new group
  only when exactly one group has the requested name, destinations,
  description and tags.
- Icons are not managed: every create and update sends no icon, which
  clears an icon set in the control panel.

## Import

The identifier is `group_id`:

```crn
import {
  to = sakura.simple_notification.Group 'ops'
  id = '123700020001'
}

let ops = sakura.simple_notification.Group {
  name         = 'ops'
  destinations = ['123700010001']
}
```
