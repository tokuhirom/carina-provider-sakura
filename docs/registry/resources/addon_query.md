# sakura.addon.Query

An Add-on query service. SAKURA Cloud deploys it as an Azure resource group.

## Example

```crn
let query = sakura.addon.Query {
  location = 'japaneast'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `location` | string | no | `japaneast` | replaces the query service |

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_group_name` | string | Resource group the query service is deployed in |
| `deployment_name` | string | Deployment that created the query service |
| `url` | string | Control panel URL of the query service |

## Lifecycle

- **Create** waits for the deployment, which can take minutes: Carina
  polls its status until it succeeds, then reads the add-on back. A
  failed deployment fails the apply; delete the add-on and apply again.
- **Update**: none. The API cannot change an add-on, so every argument
  replaces the query service.
- **Delete** removes the resource group; one that is already gone
  counts as deleted.
- If the create request times out, the provider does not adopt an
  add-on (the API names resource groups): check for a new one before
  applying again.

## Import

The identifier is `<resource_group_name>/<deployment_name>`:

```crn
import {
  to = sakura.addon.Query 'query'
  id = 'rg-query-0001/deploy-query-0001'
}

let query = sakura.addon.Query {
  location = 'japaneast'
}
```
