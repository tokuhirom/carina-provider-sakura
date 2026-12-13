# sakura.eventbus.Schedule

An EventBus schedule: runs a
[process configuration](eventbus_process_configuration.md) periodically,
either by a crontab or every `recurring_step` `recurring_unit`.

The Terraform provider calls this resource `sakura_eventbus_schedule`.

## Example

```crn
let nightly = sakura.eventbus.Schedule {
  name                     = 'nightly'
  process_configuration_id = '113700000100'
  starts_at                = 1767193200000
  crontab                  = '0 3 * * *'
}

let hourly = sakura.eventbus.Schedule {
  name                     = 'hourly'
  process_configuration_id = '113700000100'
  starts_at                = 1767193200000
  recurring_step           = 1
  recurring_unit           = hour
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `process_configuration_id` | string | yes | | in place |
| `starts_at` | int | yes | | in place |
| `crontab` | string | one of | | in place |
| `recurring_step` | int | one of | | in place |
| `recurring_unit` | `min`, `hour` or `day` | with `recurring_step` | | in place |
| `description` | string | no | | in place |
| `tags` | list of string | no | | in place |

- `starts_at`: when the schedule starts, in milliseconds since the Unix
  epoch.
- Set exactly one of `crontab` (five fields, interpreted in JST) and
  `recurring_step` with `recurring_unit` (a bare identifier).

Removing `description` or `tags` from the configuration clears them.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `schedule_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Delete** removes the schedule. A schedule that is already gone
  counts as deleted.
- If the create request times out, the provider adopts the new schedule
  only when exactly one has the requested name, settings, description
  and tags.
- Icons are not managed.

## Import

The identifier is `schedule_id`:

```crn
import {
  to = sakura.eventbus.Schedule 'nightly'
  id = '113700000200'
}

let nightly = sakura.eventbus.Schedule {
  name                     = 'nightly'
  process_configuration_id = '113700000100'
  starts_at                = 1767193200000
  crontab                  = '0 3 * * *'
}
```
