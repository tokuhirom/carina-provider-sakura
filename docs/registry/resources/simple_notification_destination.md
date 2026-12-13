# sakura.simple_notification.Destination

A Simple Notification (シンプル通知) destination: an email address or a
webhook URL. Notifications reach a destination through a
[group](simple_notification_group.md).

The Terraform provider calls this resource
`sakura_simple_notification_destination`.

## Example

```crn
let ops_mail = sakura.simple_notification.Destination {
  name  = 'ops mail'
  type  = email
  value = 'ops@example.com'
  tags  = ['ops']
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `type` | `email` or `webhook` | yes | | in place |
| `value` | string | yes | | in place |
| `description` | string | no | | in place |
| `tags` | list of string | no | | in place |

- `type` is written as a bare identifier (`email`, `webhook`), not a
  quoted string.
- `value`: the email address or the webhook URL.
- Names do not have to be unique.

Removing `description` or `tags` from the configuration clears them.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `destination_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Delete** removes the destination. A destination that is already
  gone counts as deleted.
- If the create request times out, the provider adopts the new
  destination only when exactly one destination has the requested
  name, settings, description and tags. Otherwise it reports that
  nothing was created and names the destination to check for.
- Icons are not managed: every create and update sends no icon, which
  clears an icon set in the control panel.

## Import

The identifier is `destination_id`:

```crn
import {
  to = sakura.simple_notification.Destination 'ops_mail'
  id = '123700010001'
}

let ops_mail = sakura.simple_notification.Destination {
  name  = 'ops mail'
  type  = email
  value = 'ops@example.com'
}
```
