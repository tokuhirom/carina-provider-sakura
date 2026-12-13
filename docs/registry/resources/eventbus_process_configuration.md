# sakura.eventbus.ProcessConfiguration

An EventBus process configuration (実行設定): what to do when a
[schedule](eventbus_schedule.md) or [trigger](eventbus_trigger.md)
fires. It sends a Simple Notification, puts a SimpleMQ message, or runs
an autoscale action.

The Terraform provider calls this resource
`sakura_eventbus_process_configuration`.

## Example

```crn
let notify = sakura.eventbus.ProcessConfiguration {
  name        = 'notify ops'
  destination = simplenotification
  parameters  = {
    group_id = '123456789012'
    message  = 'The nightly job ran'
  }

  sakura_access_token        = secret(env('EVENTBUS_ACCESS_TOKEN'))
  sakura_access_token_secret = secret(env('EVENTBUS_ACCESS_TOKEN_SECRET'))
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `destination` | `simplenotification`, `simplemq` or `autoscale` | yes | | in place |
| `parameters` | map | yes | | in place |
| `sakura_access_token` | string (write-only) | no | | in place |
| `sakura_access_token_secret` | string (write-only) | no | | in place |
| `simplemq_api_key` | string (write-only) | no | | in place |
| `description` | string | no | | in place |
| `tags` | list of string | no | | in place |

- `destination` is written as a bare identifier, not a quoted string.
- `parameters`: the destination's parameters, written as a map. The
  provider sends them as the JSON string the API expects. Use
  `group_id` and `message` for `simplenotification`, `queue_name` and
  `content` for `simplemq`, and `action` and `resource_id` for
  `autoscale`.
- Credentials EventBus uses to reach the destination: an access token
  and its secret for `simplenotification` and `autoscale`, the queue's
  API key for `simplemq`. Set the token and its secret together. They
  are write-only: the provider never reads them back. Wrap them in
  `secret(...)` so that Carina keeps only a hash in its state; a changed
  value is sent again. Removing one from the configuration leaves it
  set in SAKURA Cloud, because the API cannot unset it.
- EventBus takes an API key (access token and secret) here, not a
  service principal key; this is the API's own setting and unrelated to
  how the provider authenticates.

Removing `description` or `tags` from the configuration clears them.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `process_configuration_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Create** makes the process configuration, then sends the
  credentials. If sending them fails, the process configuration is
  tracked anyway and the next apply sends them again.
- **Delete** removes the process configuration. One that is already
  gone counts as deleted.
- If the create request times out, the provider adopts the new process
  configuration only when exactly one has the requested name, settings,
  description and tags.
- Icons are not managed.

## Import

The identifier is `process_configuration_id`. Credentials cannot be
read, so the first apply after an import sends them:

```crn
import {
  to = sakura.eventbus.ProcessConfiguration 'notify'
  id = '113700000100'
}

let notify = sakura.eventbus.ProcessConfiguration {
  name        = 'notify ops'
  destination = simplenotification
  parameters  = {
    group_id = '123456789012'
    message  = 'The nightly job ran'
  }
}
```
