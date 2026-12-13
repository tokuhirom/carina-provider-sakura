# sakura.addon.Streaming

An Add-on streaming service (Azure Stream Analytics). SAKURA Cloud deploys it as an Azure resource group.

## Example

```crn
let streaming = sakura.addon.Streaming {
  unit_count = '10'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `location` | string | no | `japaneast` | replaces the streaming service |
| `unit_count` | string | yes |  | replaces the streaming service |

- `unit_count`: Streaming units: `3` (1/3 unit), `7` (2/3 unit), or `10` to `660` in steps of 10 (ten times the units).

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_group_name` | string | Resource group the streaming service is deployed in |
| `deployment_name` | string | Deployment that created the streaming service |
| `url` | string | Control panel URL of the streaming service |

## Lifecycle

- **Create** waits for the deployment, which can take minutes: Carina
  polls its status until it succeeds, then reads the add-on back. A
  failed deployment fails the apply; delete the add-on and apply again.
- **Update**: none. The API cannot change an add-on, so every argument
  replaces the streaming service.
- **Delete** removes the resource group; one that is already gone
  counts as deleted.
- If the create request times out, the provider does not adopt an
  add-on (the API names resource groups): check for a new one before
  applying again.

## Import

The identifier is `<resource_group_name>/<deployment_name>`:

```crn
import {
  to = sakura.addon.Streaming 'streaming'
  id = 'rg-streaming-0001/deploy-streaming-0001'
}

let streaming = sakura.addon.Streaming {
  unit_count = '10'
}
```
