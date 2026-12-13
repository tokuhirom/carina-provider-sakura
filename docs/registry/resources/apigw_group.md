# sakura.apigw.Group

An API Gateway group. [Users](apigw_user.md) in a group may call the
[routes](apigw_route.md) that list it in `authorized_group_ids`.

## Example

```crn
let readers = sakura.apigw.Group {
  name = 'readers'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `tags` | list of string | no | | in place |

- `name`: letters, digits and underscores.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `group_id` | string | Group ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** changes the name and tags in place.
- **Delete** removes the group; one that is already gone counts as
  deleted.
- If the create request times out, the provider adopts the group only
  when exactly one group has the requested name.

## Import

The identifier is the group ID:

```crn
import {
  to = sakura.apigw.Group 'readers'
  id = '5c0d7f1e-2a3b-4c5d-8e6f-7a8b9c0d1e2f'
}

let readers = sakura.apigw.Group {
  name = 'readers'
}
```
