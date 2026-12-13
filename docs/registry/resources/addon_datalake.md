# sakura.addon.Datalake

An Add-on data lake (Azure Data Lake Storage). SAKURA Cloud deploys it as an Azure resource group.

## Example

```crn
let datalake = sakura.addon.Datalake {
  performance = 1
  redundancy  = 3
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `location` | string | no | `japaneast` | replaces the data lake |
| `performance` | int | yes |  | replaces the data lake |
| `redundancy` | int | yes |  | replaces the data lake |

- `performance`: `1` (Standard) or `2` (Premium).
- `redundancy`: `1` (LRS), `2` (GRS), `3` (ZRS) or `4` (GZRS).

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_group_name` | string | Resource group the data lake is deployed in |
| `deployment_name` | string | Deployment that created the data lake |
| `url` | string | Control panel URL of the data lake |

## Lifecycle

- **Create** waits for the deployment, which can take minutes: Carina
  polls its status until it succeeds, then reads the add-on back. A
  failed deployment fails the apply; delete the add-on and apply again.
- **Update**: none. The API cannot change an add-on, so every argument
  replaces the data lake.
- **Delete** removes the resource group. Deleting it loses the data in
  the data lake, so it is protected by default (`prevent_destroy`, see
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
  to = sakura.addon.Datalake 'datalake'
  id = 'rg-datalake-0001/deploy-datalake-0001'
}

let datalake = sakura.addon.Datalake {
  performance = 1
  redundancy  = 3
}
```
