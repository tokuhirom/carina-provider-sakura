# sakura.addon.Ai

An Add-on AI service (Azure AI Services). SAKURA Cloud deploys it as an Azure resource group.

## Example

```crn
let ai = sakura.addon.Ai {
  sku = 1
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `location` | string | no | `japaneast` | replaces the AI service |
| `sku` | int | no | `1` | replaces the AI service |

- `sku`: SKU: `1` (S0), the only one.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_group_name` | string | Resource group the AI service is deployed in |
| `deployment_name` | string | Deployment that created the AI service |
| `url` | string | Control panel URL of the AI service |

## Lifecycle

- **Create** waits for the deployment, which can take minutes: Carina
  polls its status until it succeeds, then reads the add-on back. A
  failed deployment fails the apply; delete the add-on and apply again.
- **Update**: none. The API cannot change an add-on, so every argument
  replaces the AI service.
- **Delete** removes the resource group; one that is already gone
  counts as deleted.
- If the create request times out, the provider does not adopt an
  add-on (the API names resource groups): check for a new one before
  applying again.

## Import

The identifier is `<resource_group_name>/<deployment_name>`:

```crn
import {
  to = sakura.addon.Ai 'ai'
  id = 'rg-ai-0001/deploy-ai-0001'
}

let ai = sakura.addon.Ai {
  sku = 1
}
```
