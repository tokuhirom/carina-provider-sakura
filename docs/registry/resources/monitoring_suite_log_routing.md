# sakura.monitoring_suite.LogRouting

A Monitoring Suite log routing: sends a service's logs to a
[log storage](monitoring_suite_log_storage.md).

## Example

```crn
let store = sakura.monitoring_suite.LogStorage {
  name = 'app-logs'
}

let appliance = sakura.monitoring_suite.LogRouting {
  log_storage_id = store.resource_id
  publisher_code = 'appliance'
  variant        = 'logs'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `log_storage_id` | string | yes | | in place |
| `publisher_code` | string | yes | | in place |
| `variant` | string | yes | | in place |
| `resource_id` | string | no | | in place |

- `publisher_code` and `variant` name the service that sends the
  logs and which of its telemetry. The API's publishers list
  (`GET /publishers/`) shows the codes and variants.
- `resource_id`: the ID of the resource whose logs are routed, for
  publishers that need one.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `routing_id` | string | Routing UID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** changes every argument in place.
- **Delete** removes the routing; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt a
  routing (routings have no name): check for a new routing before
  applying again.

## Import

The identifier is the routing UID:

```crn
import {
  to = sakura.monitoring_suite.LogRouting 'appliance'
  id = '2f3e4d5c-6b7a-4891-8a2b-3c4d5e6f7a8b'
}

let appliance = sakura.monitoring_suite.LogRouting {
  log_storage_id = '113700000100'
  publisher_code = 'appliance'
  variant        = 'logs'
}
```
