# sakura.monitoring_suite.Dashboard

A Monitoring Suite dashboard (a dashboard project in the API). The API
holds only its name and description; what the dashboard shows is not
part of the API.

## Example

```crn
let overview = sakura.monitoring_suite.Dashboard {
  name        = 'app-overview'
  description = 'Metrics of the app'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `dashboard_id` | string | Dashboard ID assigned by SAKURA Cloud |
| `resource_id` | string | Resource ID of the dashboard |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** changes the name and description in place.
- **Delete** removes the dashboard; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt a
  dashboard (names need not be unique): check for a new dashboard
  before applying again.

## Import

The identifier is the dashboard ID:

```crn
import {
  to = sakura.monitoring_suite.Dashboard 'overview'
  id = '113700000400'
}

let overview = sakura.monitoring_suite.Dashboard {
  name = 'app-overview'
}
```
