# sakura.addon.Search

An Add-on search service (Azure AI Search). SAKURA Cloud deploys it as an Azure resource group.

## Example

```crn
let search = sakura.addon.Search {
  sku             = 2
  replica_count   = 1
  partition_count = 1
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `location` | string | no | `japaneast` | replaces the search service |
| `sku` | int | yes |  | replaces the search service |
| `replica_count` | int | yes |  | replaces the search service |
| `partition_count` | int | yes |  | replaces the search service |

- `sku`: `1` (Free), `2` (Basic), `3` (Standard), `4` (Standard2), `5` (Standard3), `6` (Standard3HD), `7` (StorageOptimizedL1) or `8` (StorageOptimizedL2).
- `replica_count`: Replicas, `1` to `12`; `2` and more need a SKU other than Free, `4` and more one other than Free and Basic.
- `partition_count`: Partitions: `1`, `2`, `3`, `4`, `6` or `12`; replicas × partitions is at most 1 (Free), 9 (Basic) or 36 (others).

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_group_name` | string | Resource group the search service is deployed in |
| `deployment_name` | string | Deployment that created the search service |
| `url` | string | Control panel URL of the search service |

## Lifecycle

- **Create** waits for the deployment, which can take minutes: Carina
  polls its status until it succeeds, then reads the add-on back. A
  failed deployment fails the apply; delete the add-on and apply again.
- **Update**: none. The API cannot change an add-on, so every argument
  replaces the search service.
- **Delete** removes the resource group. Deleting it loses the data in
  the search service, so it is protected by default (`prevent_destroy`, see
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
  to = sakura.addon.Search 'search'
  id = 'rg-search-0001/deploy-search-0001'
}

let search = sakura.addon.Search {
  sku             = 2
  replica_count   = 1
  partition_count = 1
}
```
