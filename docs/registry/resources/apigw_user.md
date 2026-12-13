# sakura.apigw.User

An API Gateway user: a client that calls [routes](apigw_route.md), with
the credentials it authenticates with and the [groups](apigw_group.md)
it is in.

## Example

```crn
let readers = sakura.apigw.Group {
  name = 'readers'
}

let alice = sakura.apigw.User {
  name      = 'alice'
  custom_id = 'A-1'
  group_ids = [readers.group_id]

  authentication = {
    basic_auth = {
      username = 'alice'
      password = secret(env('ALICE_PASSWORD'))
    }
  }
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `custom_id` | string | no | | in place |
| `tags` | list of string | no | | in place |
| `ip_restriction` | `{ restricted_by, ips }` | no | none | in place |
| `group_ids` | unordered list of string | no | none | in place |
| `authentication` | block | no | none | in place, see below |

- `name`: letters, digits and underscores.
- `ip_restriction`: `restricted_by` is `allowIps` (only the listed
  addresses) or `denyIps` (all but them); `ips` are IPv4 addresses.
- `authentication` holds one block per kind of credential. Which one a
  client must use is set by the service's `authentication`.
  - `basic_auth`: `username` and `password`.
  - `jwt`: `key`, `secret` and `algorithm` (`HS256`, `HS384` or
    `HS512`).
  - `hmac_auth`: `username` and `secret`.

`password` and `secret` are write-only: write them with `secret(...)`,
for example `secret(env('ALICE_PASSWORD'))`. They are never read back,
so a change made outside Carina is not detected.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `user_id` | string | User ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Create** adds the user, then puts it in its groups, then registers
  its credentials.
- **Update** changes the user, its groups and its credentials in place.
  Credentials can be added or changed but not removed, because the API
  merges new credentials into the old ones: removing `authentication` or
  one of its blocks fails. Replace the user to remove credentials.
- **Delete** removes the user; one that is already gone counts as
  deleted.
- If the create request times out, the provider adopts the user only
  when exactly one user has the requested name.

## Import

The identifier is the user ID. After an import, the next apply sends
the credentials again, because their secrets cannot be read:

```crn
import {
  to = sakura.apigw.User 'alice'
  id = '7d3e9a1b-4c5d-4e6f-8a7b-9c0d1e2f3a4b'
}

let alice = sakura.apigw.User {
  name = 'alice'
}
```
