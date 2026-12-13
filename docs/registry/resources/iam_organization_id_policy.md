# sakura.iam.OrganizationIdPolicy

The ID policy of the organization: who holds the ID roles that manage
users, groups and sign-in settings. IAM roles on projects and folders
are granted with [sakura.iam.Policy](iam_policy.md) instead.

The resource owns the **whole** policy: creating it replaces the
bindings the organization had, and bindings that are not in the
configuration are removed on the next apply. Write it once.

The Terraform provider calls this resource
`sakura_iam_organization_id_policy`.

## Example

```crn
let ops = sakura.iam.Group {
  name = 'ops'
}

let id_policy = sakura.iam.OrganizationIdPolicy {
  bindings = [
    {
      role       = 'admin'
      principals = [
        { type = user, id = '100000000010' },
      ]
    },
    {
      role       = 'member'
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
| `bindings` | list of `{ role, principals }` | yes | | in place |

- `bindings`: `role` is an ID role ID such as `admin` or `member`;
  `principals` lists who holds it, each as `{ type, id }` where `type`
  is `user`, `group` or `service_principal` (bare identifiers). The
  order of bindings and principals does not matter.

## Attributes

None besides the arguments.

## Lifecycle

- **Create** and **update** replace the whole policy.
- **Destroy is prevented by default**, because removing the ID policy's
  bindings can leave nobody able to manage users. To remove the
  resource, first add `directives { prevent_destroy = false }` to it
  and apply, then remove it and apply again.
- **Delete removes every binding**; the policy itself stays.

## Import

The identifier is `organization`:

```crn
import {
  to = sakura.iam.OrganizationIdPolicy 'id_policy'
  id = 'organization'
}

let id_policy = sakura.iam.OrganizationIdPolicy {
  bindings = [
    {
      role       = 'admin'
      principals = [
        { type = user, id = '100000000010' },
      ]
    },
  ]
}
```
