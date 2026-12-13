# sakura.simple_mq.Queue

A [SimpleMQ](https://manual.sakura.ad.jp/cloud/appliance/simplemq/index.html)
message queue. Applications send and receive messages through the
SimpleMQ API with an API key issued for the queue.

The Terraform provider calls this resource `sakura_simple_mq`. Provider
v0.1.1 named it `sakura.simplemq.Queue`.

## Example

```crn
let jobs = sakura.simple_mq.Queue {
  name        = 'background-jobs'
  description = 'Jobs for the worker pool'
  tags        = ['app', 'jobs']

  visibility_timeout_seconds = 120
  expire_seconds             = 86400
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | replaces |
| `description` | string | no | | in place |
| `tags` | list of string | no | | in place |
| `visibility_timeout_seconds` | int | no | `30` | in place |
| `expire_seconds` | int | no | `345600` (4 days) | in place |

- `name`: unique in the account. 5 to 64 letters, digits and hyphens;
  it starts and ends with a letter or digit and has no two hyphens in a
  row (`my-own-queue-00`). SAKURA Cloud cannot rename a queue, so a new
  name replaces it, and the replacement loses the messages in the old
  queue.
- `visibility_timeout_seconds`: how long a received message stays
  hidden from other receivers before it is delivered again, 5 to 900.
- `expire_seconds`: how long an unprocessed message is kept, 60 to
  1209600 (14 days).

Removing `description` or `tags` from the configuration clears them.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `queue_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Create** makes the queue with SAKURA Cloud's default settings, then
  applies `visibility_timeout_seconds` and `expire_seconds` if they
  differ. If the second step fails, the queue is still recorded, and
  the next `apply` sets the remaining settings.
- If the create request times out, the provider looks the queue up by
  its name, which is unique, and adopts it.
- **Delete** removes the queue and **discards every message in it**. A
  queue that is already gone counts as deleted.
- **API keys are not managed.** A queue needs an API key before
  applications can use it. After `apply`, issue one with the
  [skr](https://github.com/sacloud/skr) CLI, which authenticates with
  a service principal key like this provider:

  ```bash
  skr simplemq-api rotate-api-key <queue_id> > simplemq.key
  ```

  Each run invalidates the previous key and prints a new one, so store
  it in your secret manager rather than re-running it. The provider
  does not issue keys, because Carina would store a key returned by the
  provider in plain text in its state file.

## Import

The identifier is `queue_id`:

```crn
import {
  to = sakura.simple_mq.Queue 'jobs'
  id = '113700000020'
}

let jobs = sakura.simple_mq.Queue {
  name = 'background-jobs'
}
```
