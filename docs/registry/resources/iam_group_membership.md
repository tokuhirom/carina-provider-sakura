# sakura.iam.GroupMembership

The users in an [IAM group](iam_group.md). The list replaces the
group's members, so declare one membership per group, and leave it out
to manage the members in the control panel instead.

The Terraform provider has no such resource.

## Example

```crn
let ops = sakura.iam.Group {
  name = 'ops'
}

let ops_members = sakura.iam.GroupMembership {
  group_id        = ops.group_id
  compat_user_ids = ['111100000001', '111100000002']
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `group_id` | string | yes | | replaces the membership |
| `compat_user_ids` | unordered list of string | yes | | in place |

- `compat_user_ids`: IDs of the users (the API calls them compat
  users), at least one. To empty the group, remove the membership.

## Attributes

None besides the arguments.

## Lifecycle

- **Create** and **Update** replace the group's members with the list.
  Members added in the control panel are removed.
- **Delete** removes every member and keeps the group. A group that is
  already gone counts as deleted.
- A group with no members has no membership: if someone empties the
  group outside Carina, the next plan creates the membership again.

## Import

The identifier is the group ID:

```crn
import {
  to = sakura.iam.GroupMembership 'ops_members'
  id = '100000000003'
}

let ops_members = sakura.iam.GroupMembership {
  group_id        = '100000000003'
  compat_user_ids = ['111100000001']
}
```
