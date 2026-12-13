# sakura.apprun_shared.Application

An AppRun (shared) application: containers that SAKURA Cloud runs and
scales on demand, served at a public URL.

Every change deploys a new version of the application, and the new
version takes all the traffic. Splitting traffic between versions is not
supported yet. (The Terraform provider's `sakura_apprun_shared` has a
`traffics` argument for that.)

## Example

```crn
let web = sakura.apprun_shared.Application {
  name      = 'example-web'
  port      = 8080
  max_scale = 2

  components = [
    {
      name       = 'web'
      max_cpu    = '0.5'
      max_memory = '1Gi'
      deploy_source = {
        container_registry = {
          image    = 'ghcr.io/example/web:1.0'
          server   = 'ghcr.io'
          username = 'example'
          password = secret(env('REGISTRY_TOKEN'))
        }
      }
      env    = [{ key = 'LOG_LEVEL', value = 'info' }]
      secret = [{ key = 'API_TOKEN', value = secret(env('API_TOKEN')) }]
      probe  = { http_get = { path = '/healthz', port = 8080 } }
    },
  ]

  packet_filter = {
    enabled  = true
    settings = [{ from_ip = '192.0.2.0', from_ip_prefix_length = 24 }]
  }
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | replaces the application |
| `port` | int | yes | | in place |
| `timeout_seconds` | int | no | `60` | in place |
| `min_scale` | int | no | `0` | in place |
| `max_scale` | int | no | `10` | in place |
| `scale_target_concurrency` | int | no | `100` | in place |
| `components` | list of component blocks | yes | | in place |
| `packet_filter` | `{ enabled, settings }` | no | off | in place |

- `name`: unique in the project, 1 to 255 characters.
- `port`: the port the containers listen on. 8008, 8012, 8013, 8022,
  9090 and 9091 are reserved.
- `timeout_seconds`: 1 to 300. `min_scale`: 0 to 10. `max_scale`: 1 to
  10. `scale_target_concurrency`: 50 to 200 concurrent requests per
  instance.
- `components`: each component has
  - `name`;
  - `max_cpu` and `max_memory`: `'0.5'` with `'1Gi'`, `'1'` with `'1Gi'`
    or `'2Gi'`, or `'2'` with `'2Gi'` or `'4Gi'`;
  - `deploy_source.container_registry`: `image`, and `server`,
    `username` and `password` when the registry needs credentials
    (SAKURA Cloud Container Registry, Docker Hub or GitHub Container
    Registry);
  - `env`: environment variables, read back in plain text;
  - `secret`: environment variables whose values are never read back;
  - `probe.http_get`: `path`, `port` and optional `headers` (`name`,
    `value`).
  `K_SERVICE`, `K_CONFIGURATION`, `K_REVISION` and `PORT` cannot be
  used as variable names. Order of `env` and `secret` does not matter.
- `packet_filter`: when `enabled`, only the listed sources (at most 10)
  reach the application. Leaving it out turns the filter off.

`password` and secret `value`s are write-only: SAKURA Cloud never returns
them, so Carina compares them with what it sent last. Write them with
`secret(...)` to keep them out of plan output and state.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `application_id` | string | Application ID assigned by SAKURA Cloud |
| `public_url` | string | URL the application is served at |
| `status` | string | `Healthy`, `Deploying` or `UnHealthy` |
| `resource_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Create** signs the project up for AppRun the first time (as the
  control panel and the Terraform provider do), creates the
  application, then sets the packet filter.
- **Update** deploys a new version with the whole configuration and
  gives it all the traffic. Carina sends the write-only values again with
  every update.
- **Delete** removes the application and its versions; an application
  that is already gone counts as deleted.
- If the create request times out, the provider adopts the application
  when one has the requested name (names are unique in a project).

## Import

The identifier is the application ID:

```crn
import {
  to = sakura.apprun_shared.Application 'web'
  id = '0f6b3a7e-6c1d-4a51-9c39-1f0d6f7b8a10'
}

let web = sakura.apprun_shared.Application {
  name = 'example-web'
  port = 8080

  components = [
    {
      name          = 'web'
      max_cpu       = '0.5'
      max_memory    = '1Gi'
      deploy_source = { container_registry = { image = 'nginx:latest' } }
    },
  ]
}
```
