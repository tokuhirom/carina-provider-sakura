# sakura.object_storage.Permission

An Object Storage permission: which [buckets](object_storage_bucket.md)
of a site its access keys can read or write.

Access keys are not managed by this resource: their secrets would be
stored in the state as plain text. Issue keys for the permission in the
control panel. (The Terraform provider's `sakura_object_storage_permission`
also issues a key; this resource does not.)

## Example

```crn
let assets = sakura.object_storage.Bucket {
  site_id = 'isk01'
  name    = 'example-assets'
}

let deploy = sakura.object_storage.Permission {
  site_id         = 'isk01'
  display_name    = 'deploy'
  bucket_controls = [
    { bucket_name = assets.name, can_read = true, can_write = true },
  ]
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `site_id` | string | yes | | replaces the permission |
| `display_name` | string | yes | | in place |
| `bucket_controls` | list of `{ bucket_name, can_read, can_write }` | yes | | in place |

- `bucket_controls`: one entry per bucket of the site; `can_read` and
  `can_write` default to `false`. Order does not matter.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `permission_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** replaces the name and bucket controls.
- **Delete** removes the permission and its keys; a permission that is
  already gone counts as deleted.
- If the create request times out, the provider adopts the permission
  only when exactly one in the site has the requested name.

## Import

The identifier is `<site_id>/<permission_id>`:

```crn
import {
  to = sakura.object_storage.Permission 'deploy'
  id = 'isk01/100000000020'
}

let deploy = sakura.object_storage.Permission {
  site_id         = 'isk01'
  display_name    = 'deploy'
  bucket_controls = [
    { bucket_name = 'example-assets', can_read = true },
  ]
}
```
