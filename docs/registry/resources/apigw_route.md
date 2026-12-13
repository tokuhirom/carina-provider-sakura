# sakura.apigw.Route

An API Gateway route: which requests reach a [service](apigw_service.md).

## Example

```crn
let backend = sakura.apigw.Service {
  subscription_id = '3f1e2d3c-4b5a-6978-8a9b-0c1d2e3f4a5b'
  name            = 'backend'
  protocol        = 'https'
  host            = 'backend.example.com'
  port            = 443
}

let api = sakura.apigw.Route {
  service_id = backend.service_id
  name       = 'api'
  path       = '/api'
  methods    = ['GET', 'POST']

  # Only users in this group may call the route.
  authorized_group_ids = ['5c0d7f1e-2a3b-4c5d-8e6f-7a8b9c0d1e2f']

  ip_restriction = {
    restricted_by = 'allowIps'
    ips           = ['192.0.2.10']
  }
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `service_id` | string | yes | | replaces the route |
| `name` | string | yes | | in place |
| `tags` | list of string | no | | in place |
| `protocols` | string | no | `'https'` | in place |
| `path` | string | no | | in place |
| `hosts` | list of string | no | | in place |
| `methods` | list of string | no | every method | in place |
| `https_redirect_status_code` | int | no | `426` | in place |
| `regex_priority` | int | no | `0` | in place |
| `strip_path` | bool | no | `true` | in place |
| `preserve_host` | bool | no | `false` | in place |
| `request_buffering` | bool | no | `true` | in place |
| `response_buffering` | bool | no | `true` | in place |
| `ip_restriction` | `{ restricted_by, ips }` | no | none | in place |
| `authorized_group_ids` | unordered list of string | no | every client | in place |

- `name`: letters, digits and underscores.
- `hosts`: the service's `route_host` or the names of
  [custom domains](apigw_domain.md).
- `methods`: `GET`, `POST`, `PUT`, `DELETE`, `PATCH`, `OPTIONS`, `HEAD`,
  `CONNECT` and `TRACE`.
- `https_redirect_status_code`: what plain HTTP requests get: 301, 302,
  303, 307, 308 or 426.
- `ip_restriction`: `restricted_by` is `allowIps` (only the listed
  addresses) or `denyIps` (all but them); `ips` are IPv4 addresses.

- `authorized_group_ids`: IDs of the [groups](apigw_group.md) whose
  [users](apigw_user.md) may call the route. Leave it out to let every
  client that passes the service's authentication call it.

Request and response transformations are not supported yet.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `route_id` | string | Route ID assigned by SAKURA Cloud |
| `host` | string | Host name the route is served at |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** replaces the whole configuration. A change to
  `authorized_group_ids` alone only updates the route's authorization.
- **Delete** removes the route; one that is already gone counts as
  deleted.
- If the create request times out, the provider adopts the route only
  when exactly one of the service's routes has the requested name.

## Import

The identifier is `<service_id>/<route_id>`:

```crn
import {
  to = sakura.apigw.Route 'api'
  id = '8e2f6d0a-1a2b-4c3d-8e9f-0a1b2c3d4e5f/0f6b3a7e-6c1d-4a51-9c39-1f0d6f7b8a10'
}

let api = sakura.apigw.Route {
  service_id = '8e2f6d0a-1a2b-4c3d-8e9f-0a1b2c3d4e5f'
  name       = 'api'
  path       = '/api'
}
```
