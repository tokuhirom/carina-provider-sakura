# sakura.addon.Ddos

An Add-on DDoS protection: protects an origin with Azure Front Door's DDoS protection. SAKURA Cloud deploys it as an Azure resource
group with a Front Door profile, an endpoint with one route, and one
origin.

## Example

```crn
let ddos = sakura.addon.Ddos {
  pricing_level = 1
  patterns      = ['/*']
  origin = {
    host_name   = 'origin.example.com'
    host_header = 'www.example.com'
  }
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `location` | string | no | `japaneast` | replaces the DDoS protection |
| `pricing_level` | int | yes | | replaces the DDoS protection |
| `patterns` | list(string) | yes | | replaces the DDoS protection |
| `origin` | block | yes | | replaces the DDoS protection |

- `pricing_level`: Front Door pricing level, `1` (Standard) or `2`
  (Premium).
- `patterns`: path patterns of the route, such as `/*`. Each starts with
  `/`, and `*` may only end a pattern, after `/`.
- `origin`: where the route sends requests.
  - `host_name`: a domain name, IPv4 or IPv6 address, up to 100
    characters.
  - `host_header`: the host header sent to the origin, up to 100
    characters.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_group_name` | string | Resource group the DDoS protection is deployed in |
| `deployment_name` | string | Deployment that created the DDoS protection |
| `url` | string | Control panel URL of the DDoS protection |

## Lifecycle

- **Create** waits for the deployment and then for the endpoint's route,
  which can take minutes: Carina polls until both are ready, then reads
  the add-on back. A failed deployment fails the apply; delete the
  add-on and apply again.
- **Update**: none. The API cannot change an add-on, so every argument
  replaces the DDoS protection.
- **Delete** removes the resource group; one that is already gone
  counts as deleted.
- If the create request times out, the provider does not adopt an
  add-on (the API names resource groups): check for a new one before
  applying again.

## Import

The identifier is `<resource_group_name>/<deployment_name>`:

```crn
import {
  to = sakura.addon.Ddos 'ddos'
  id = 'rg-ddos-0001/deploy-ddos-0001'
}

let ddos = sakura.addon.Ddos {
  pricing_level = 1
  patterns      = ['/*']
  origin = {
    host_name   = 'origin.example.com'
    host_header = 'www.example.com'
  }
}
```
