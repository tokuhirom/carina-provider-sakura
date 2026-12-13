# sakura.iam.ServicePrincipal

An IAM service principal: a non-human identity in a project, for tools
and automation such as Carina itself. Sign in as it with a
[service principal key](iam_service_principal_key.md).

The Terraform provider calls this resource `sakura_iam_service_principal`.

## Example

```crn
let deployer = sakura.iam.ServicePrincipal {
  name        = 'deployer'
  description = 'CI deployments'
  project_id  = '100000000002'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `project_id` | string | yes | | replaces the service principal |
| `description` | string | no | | in place |

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `service_principal_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Delete** removes the service principal and its keys. A service
  principal that is already gone counts as deleted.
- Roles are granted with IAM policies, which are not managed yet.
- If the create request times out, the provider adopts the new service
  principal only when exactly one in the project has the requested name
  and description.

## Import

The identifier is `service_principal_id`:

```crn
import {
  to = sakura.iam.ServicePrincipal 'deployer'
  id = '100000000004'
}

let deployer = sakura.iam.ServicePrincipal {
  name       = 'deployer'
  project_id = '100000000002'
}
```
