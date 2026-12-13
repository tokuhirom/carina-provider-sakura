# sakura.object_storage.BucketEncryptionConfig

Server-side encryption of an Object Storage
[bucket](object_storage_bucket.md) with a [KMS key](kms_key.md).

The Terraform provider calls this resource
`sakura_object_storage_bucket_encryption_config`.

## Example

```crn
let data_key = sakura.kms.Key {
  name = 'object storage'
}

let data = sakura.object_storage.Bucket {
  site_id = 'isk01'
  name    = 'example-data'
}

let data_encryption = sakura.object_storage.BucketEncryptionConfig {
  site_id     = data.site_id
  bucket_name = data.name
  kms_key_id  = data_key.key_id
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `site_id` | string | yes | | replaces the configuration |
| `bucket_name` | string | yes | | replaces the configuration |
| `kms_key_id` | string | yes | | in place |

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `configured_at` | string | When the configuration was written (RFC 3339) |

## Lifecycle

- **Create** and **update** write the configuration.
- **Delete** removes it; a configuration that is already gone counts as
  deleted.

## Import

The identifier is `<site_id>/<bucket_name>`:

```crn
import {
  to = sakura.object_storage.BucketEncryptionConfig 'data_encryption'
  id = 'isk01/example-data'
}

let data_encryption = sakura.object_storage.BucketEncryptionConfig {
  site_id     = 'isk01'
  bucket_name = 'example-data'
  kms_key_id  = '110000000001'
}
```
