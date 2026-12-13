# sakura.object_storage.BucketReplicationConfig

Replication of an Object Storage [bucket](object_storage_bucket.md) to a
bucket in another site.

The Terraform provider calls this resource
`sakura_object_storage_bucket_replication_config`.

## Example

```crn
let data = sakura.object_storage.Bucket {
  site_id = 'isk01'
  name    = 'example-data'
}

let data_replica = sakura.object_storage.Bucket {
  site_id = 'tky01'
  name    = 'example-data-replica'
}

let data_replication = sakura.object_storage.BucketReplicationConfig {
  site_id     = data.site_id
  bucket_name = data.name
  dest_bucket = data_replica.name
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `site_id` | string | yes | | replaces the configuration |
| `bucket_name` | string | yes | | replaces the configuration |
| `dest_bucket` | string | yes | | replaces the configuration |

- `dest_bucket`: a bucket in another site of the same account.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `dest_site_id` | string | Site of the destination bucket |
| `config_status` | string | `creating` while the sites apply it, then `created` |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Delete** stops the replication; a configuration that is already gone
  counts as deleted. Replicated objects stay in the destination bucket.

## Import

The identifier is `<site_id>/<bucket_name>`:

```crn
import {
  to = sakura.object_storage.BucketReplicationConfig 'data_replication'
  id = 'isk01/example-data'
}

let data_replication = sakura.object_storage.BucketReplicationConfig {
  site_id     = 'isk01'
  bucket_name = 'example-data'
  dest_bucket = 'example-data-replica'
}
```
