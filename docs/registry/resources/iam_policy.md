# sakura.iam.Policy

The IAM policy of a [project](iam_project.md), a [folder](iam_folder.md)
or the organization: which users, [groups](iam_group.md) and
[service principals](iam_service_principal.md) hold which IAM roles.

The resource owns the **whole** policy of its target. Creating it
replaces the bindings the target already had, including grants made in
the control panel, and any binding that is not in the configuration is
removed on the next apply. Write one `sakura.iam.Policy` per target.

The Terraform provider calls this resource `sakura_iam_policy`.

## Example

```crn
let app = sakura.iam.Project {
  code = 'example-app'
  name = 'app'
}

let ops = sakura.iam.Group {
  name = 'ops'
}

let deployer = sakura.iam.ServicePrincipal {
  name       = 'deployer'
  project_id = app.project_id
}

let app_policy = sakura.iam.Policy {
  target    = project
  target_id = app.project_id
  bindings  = [
    {
      role       = 'editor'
      principals = [
        { type = service_principal, id = deployer.service_principal_id },
      ]
    },
    {
      role       = 'viewer'
      principals = [
        { type = group, id = ops.group_id },
      ]
    },
  ]
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `target` | `project`, `folder` or `organization` | yes | | replaces the resource |
| `target_id` | string | for `project` and `folder` | | replaces the resource |
| `bindings` | list of `{ role, principals }` | yes | | in place |

- `target_id`: ID of the project or folder. Omit it for the organization.
- `bindings`: the roles of the policy. `role` is an IAM role ID such as
  `owner`, `editor`, `viewer` or `resource-creator`; `principals` lists
  who holds it, each as `{ type, id }` where `type` is `user`, `group` or
  `service_principal` (bare identifiers) and `id` is the principal's ID.
  The order of bindings and principals does not matter. `bindings = []`
  removes every grant.

Roles that can only be granted at a higher level (for example
`folder-admin` on a project) are rejected by SAKURA Cloud when applied.

## Attributes

None besides the arguments.

## Lifecycle

- **Create** and **update** replace the whole policy.
- **Destroy is prevented by default**, because removing grants can lock
  people, and the service principal Carina runs as, out. To remove the
  resource, first add `directives { prevent_destroy = false }` to it and
  apply, then remove it and apply again (see
  [Activation](security_control_activation.md) for why it takes two
  steps).
- **Delete removes every binding** of the target; the (empty) policy
  itself stays, because it exists as long as the target does. The
  Terraform provider leaves the bindings in place instead.
- A policy whose project or folder is gone counts as deleted.

## Import

The identifier is `project/<project_id>`, `folder/<folder_id>` or
`organization`:

```crn
import {
  to = sakura.iam.Policy 'app_policy'
  id = 'project/100000000002'
}

let app_policy = sakura.iam.Policy {
  target    = project
  target_id = '100000000002'
  bindings  = [
    {
      role       = 'viewer'
      principals = [
        { type = user, id = '100000000010' },
      ]
    },
  ]
}
```
