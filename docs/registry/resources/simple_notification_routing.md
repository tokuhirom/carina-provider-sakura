# sakura.simple_notification.Routing

A Simple Notification (シンプル通知) routing: sends the notifications
of a source service whose labels match to a
[group](simple_notification_group.md).

The Terraform provider calls this resource
`sakura_simple_notification_routing`.

## Example

```crn
let ops = sakura.simple_notification.Group {
  name         = 'ops'
  destinations = ['123700010001']
}

let prod_alerts = sakura.simple_notification.Routing {
  name            = 'prod alerts'
  source_id       = '2'
  target_group_id = ops.group_id
  match_labels    = [
    {
      name  = 'environment'
      value = 'production'
    },
  ]
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `source_id` | string | yes | | in place |
| `target_group_id` | string | yes | | in place |
| `match_labels` | list of `{ name, value }` | no | | in place |
| `description` | string | no | | in place |
| `tags` | list of string | no | | in place |

- `source_id`: the service that sends the notifications, 1 to 12
  digits. `GET /commonserviceitem/simplenotification/sources` lists
  them; the Terraform provider documents `2` as Monitoring Suite.
- `target_group_id`: the group that receives them.
- `match_labels`: labels a notification must carry to be routed. Names
  are up to 64 letters, digits, `_` and `-`; values up to 64 printable
  ASCII characters. Omit it to route every notification of the source.

Removing `description`, `tags` or `match_labels` from the configuration
clears them.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `routing_id` | string | Resource ID assigned by SAKURA Cloud |
| `priority_rank` | int | Evaluation order among routings (1 is first) |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Priority is not managed.** The API requires `PriorityRank` in every
  request although SAKURA Cloud assigns it. Create sends `1`, as the
  Terraform provider does, and update sends back the observed
  `priority_rank`. Reorder routings in the control panel.
- **Delete** removes the routing. A routing that is already gone counts
  as deleted.
- If the create request times out, the provider adopts the new routing
  only when exactly one routing has the requested name, settings,
  description and tags.
- Icons are not managed: every create and update sends no icon, which
  clears an icon set in the control panel.

## Import

The identifier is `routing_id`:

```crn
import {
  to = sakura.simple_notification.Routing 'prod_alerts'
  id = '123700030001'
}

let prod_alerts = sakura.simple_notification.Routing {
  name            = 'prod alerts'
  source_id       = '2'
  target_group_id = '123700020001'
}
```
