# sakura.iam.Group

An IAM group of users. Grant it roles with IAM policies.

The Terraform provider calls this resource `sakura_iam_group`.

## Example

```crn
let ops = sakura.iam.Group {
  name        = 'ops'
  description = 'On-call engineers'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `group_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Delete** removes the group. A group that is already gone counts as
  deleted.
- Members are managed by
  [sakura.iam.GroupMembership](iam_group_membership.md).
- If the create request times out, the provider adopts the new group
  only when exactly one group has the requested name and description.

## Import

The identifier is `group_id`:

```crn
import {
  to = sakura.iam.Group 'ops'
  id = '100000000003'
}

let ops = sakura.iam.Group {
  name = 'ops'
}
```
