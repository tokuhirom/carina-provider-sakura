# sakura.object_storage.Bucket

An Object Storage bucket in a site. Read and write its objects with any
S3-compatible tool, using access keys of a
[permission](object_storage_permission.md).

The Terraform provider calls this resource `sakura_object_storage_bucket`.

## Example

```crn
let logs = sakura.object_storage.Bucket {
  site_id = 'isk01'
  name    = 'example-logs'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `site_id` | string | yes | | replaces the bucket |
| `name` | string | yes | | replaces the bucket |

- `site_id`: the site, for example `isk01` (Ishikari), `tky01` (Tokyo)
  or `arc02` (archive).
- `name`: unique across SAKURA Cloud; 3 to 64 lowercase letters, digits
  and hyphens, starting and ending with a letter or digit.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `resource_id` | string | Resource ID assigned by SAKURA Cloud |
| `plan` | string | `standard` or `archive`, from the site |

## Lifecycle

- **Create** first creates the site account if it does not exist yet
  (the control panel does this the first time you open a site), then the
  bucket.
- **Destroy is prevented by default**, because deleting a bucket loses
  its objects. To delete one, first add
  `directives { prevent_destroy = false }` to it and apply, then remove
  it and apply again (see [Activation](security_control_activation.md)
  for why it takes two steps). SAKURA Cloud refuses to delete a bucket
  that still holds objects.
- A bucket that is already gone counts as deleted.
- If the create request times out, the provider adopts the bucket when
  the site's account lists it.
- Objects, versioning and CORS are S3 settings and are not managed.

## Import

The identifier is `<site_id>/<name>`:

```crn
import {
  to = sakura.object_storage.Bucket 'logs'
  id = 'isk01/example-logs'
}

let logs = sakura.object_storage.Bucket {
  site_id = 'isk01'
  name    = 'example-logs'
}
```
