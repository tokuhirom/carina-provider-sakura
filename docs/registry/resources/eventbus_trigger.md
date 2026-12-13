# sakura.eventbus.Trigger

An EventBus trigger: runs a
[process configuration](eventbus_process_configuration.md) when an event
from a source matches.

The Terraform provider calls this resource `sakura_eventbus_trigger`.

## Example

```crn
let errors = sakura.eventbus.Trigger {
  name                     = 'errors'
  process_configuration_id = '113700000100'
  source                   = 'monitoring'
  types                    = ['alert']
  conditions               = [
    {
      key    = 'level'
      op     = eq
      values = ['error']
    },
    {
      key    = 'region'
      op     = in
      values = ['tk1', 'is1']
    },
  ]
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `process_configuration_id` | string | yes | | in place |
| `source` | string | yes | | in place |
| `types` | list of string | no | | in place |
| `conditions` | list of `{ key, op, values }` | no | | in place |
| `description` | string | no | | in place |
| `tags` | list of string | no | | in place |

- `types`: event types to match. Omit it to match every type.
- `conditions`: every matching event satisfies all of them. `key` is 1
  to 20 lowercase letters and digits and cannot be `data`; `op` is `eq`
  (exactly one value) or `in` (one or more values), written as a bare
  identifier.

Removing `description`, `tags`, `types` or `conditions` from the
configuration clears them.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `trigger_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Delete** removes the trigger. A trigger that is already gone counts
  as deleted.
- If the create request times out, the provider adopts the new trigger
  only when exactly one has the requested name, settings, description
  and tags.
- Icons are not managed.

## Import

The identifier is `trigger_id`:

```crn
import {
  to = sakura.eventbus.Trigger 'errors'
  id = '113700000300'
}

let errors = sakura.eventbus.Trigger {
  name                     = 'errors'
  process_configuration_id = '113700000100'
  source                   = 'monitoring'
}
```
