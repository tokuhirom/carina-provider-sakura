# sakura.addon.Dwh

An Add-on data warehouse. SAKURA Cloud deploys it as an Azure resource group.

## Example

```crn
let dwh = sakura.addon.Dwh {
  location = 'japaneast'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `location` | string | no | `japaneast` | replaces the data warehouse |

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_group_name` | string | Resource group the data warehouse is deployed in |
| `deployment_name` | string | Deployment that created the data warehouse |
| `url` | string | Control panel URL of the data warehouse |

## Lifecycle

- **Create** waits for the deployment, which can take minutes: Carina
  polls its status until it succeeds, then reads the add-on back. A
  failed deployment fails the apply; delete the add-on and apply again.
- **Update**: none. The API cannot change an add-on, so every argument
  replaces the data warehouse.
- **Delete** removes the resource group. Deleting it loses the data in
  the data warehouse, so it is protected by default (`prevent_destroy`, see
  [ADR 0009](https://github.com/tokuhirom/carina-provider-sakura/blob/main/docs/adr/0009-prevent-destroy-by-default.md)).
  Set `lifecycle { prevent_destroy = false }` to allow it. One that is
  already gone counts as deleted.
- If the create request times out, the provider does not adopt an
  add-on (the API names resource groups): check for a new one before
  applying again.

## Import

The identifier is `<resource_group_name>/<deployment_name>`:

```crn
import {
  to = sakura.addon.Dwh 'dwh'
  id = 'rg-dwh-0001/deploy-dwh-0001'
}

let dwh = sakura.addon.Dwh {
  location = 'japaneast'
}
```
