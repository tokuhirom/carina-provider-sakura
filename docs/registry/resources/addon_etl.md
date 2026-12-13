# sakura.addon.Etl

An Add-on data ETL service. SAKURA Cloud deploys it as an Azure resource group.

## Example

```crn
let etl = sakura.addon.Etl {
  location = 'japaneast'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `location` | string | no | `japaneast` | replaces the data ETL service |

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_group_name` | string | Resource group the data ETL service is deployed in |
| `deployment_name` | string | Deployment that created the data ETL service |
| `url` | string | Control panel URL of the data ETL service |

## Lifecycle

- **Create** waits for the deployment, which can take minutes: Carina
  polls its status until it succeeds, then reads the add-on back. A
  failed deployment fails the apply; delete the add-on and apply again.
- **Update**: none. The API cannot change an add-on, so every argument
  replaces the data ETL service.
- **Delete** removes the resource group; one that is already gone
  counts as deleted.
- If the create request times out, the provider does not adopt an
  add-on (the API names resource groups): check for a new one before
  applying again.

## Import

The identifier is `<resource_group_name>/<deployment_name>`:

```crn
import {
  to = sakura.addon.Etl 'etl'
  id = 'rg-etl-0001/deploy-etl-0001'
}

let etl = sakura.addon.Etl {
  location = 'japaneast'
}
```
