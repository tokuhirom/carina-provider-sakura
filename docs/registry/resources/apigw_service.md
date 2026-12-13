# sakura.apigw.Service

An API Gateway service: the backend that [routes](apigw_route.md)
forward requests to, under a [subscription](apigw_subscription.md).

## Example

```crn
let main = sakura.apigw.Subscription {
  name    = 'main'
  plan_id = '00000000-0000-4000-8000-000000000001'
}

let backend = sakura.apigw.Service {
  subscription_id = main.subscription_id
  name            = 'backend'
  protocol        = 'https'
  host            = 'backend.example.com'
  port            = 443

  cors_config = {
    access_control_allow_origins = 'https://example.com'
    credentials                  = true
  }
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `subscription_id` | string | yes | | replaces the service |
| `name` | string | yes | | in place |
| `tags` | list of string | no | | in place |
| `protocol` | string | yes | | in place |
| `host` | string | yes | | in place |
| `port` | int | yes | | in place |
| `path` | string | no | `'/'` | in place |
| `retries` | int | no | `5` | in place |
| `connect_timeout` | int | no | `60000` | in place |
| `write_timeout` | int | no | `60000` | in place |
| `read_timeout` | int | no | `60000` | in place |
| `authentication` | string | no | `'none'` | in place |
| `oidc_id` | string | no | | in place |
| `cors_config` | block | no | off | in place |

- `name`: letters, digits and underscores.
- `subscription_id`: a subscription serves one service (sakumock
  refuses a second one with 409).
- `protocol`: `http` or `https`. `host`: a host name or IPv4 address.
- Timeouts are in milliseconds.
- `authentication`: `none`, `basic`, `hmac`, `jwt` or `oidc`. With
  `basic`, `hmac` and `jwt`, clients authenticate as
  [users](apigw_user.md). With `oidc`, set `oidc_id` to the ID of
  [OIDC settings](apigw_oidc.md).
- `cors_config`: `access_control_allow_origins`,
  `access_control_allow_methods` (all methods when left out),
  `access_control_allow_headers`, `access_control_exposed_headers`,
  `credentials`, `max_age` (0 when left out), `preflight_continue` and
  `private_network`. Leaving out the block turns CORS off.

An Object Storage backend (`objectStorageConfig`) is not supported yet.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `service_id` | string | Service ID assigned by SAKURA Cloud |
| `route_host` | string | Host name the service's routes are served at |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** replaces the whole configuration.
- **Delete** removes the service; one that is already gone counts as
  deleted.
- If the create request times out, the provider adopts the service only
  when exactly one has the requested name.

## Import

The identifier is the service ID:

```crn
import {
  to = sakura.apigw.Service 'backend'
  id = '8e2f6d0a-1a2b-4c3d-8e9f-0a1b2c3d4e5f'
}

let backend = sakura.apigw.Service {
  subscription_id = '3f1e2d3c-4b5a-6978-8a9b-0c1d2e3f4a5b'
  name            = 'backend'
  protocol        = 'https'
  host            = 'backend.example.com'
  port            = 443
}
```
