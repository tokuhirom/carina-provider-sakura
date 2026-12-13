# sakura.networking_suite.SubnetGroup

A Networking Suite subnet group: a region's IPv4 address range.
[Subnets](networking_suite_subnet.md) are cut from it.

## Example

```crn
let main = sakura.networking_suite.SubnetGroup {
  name                    = 'main'
  description             = 'Private range for SAKURA Cloud services'
  ipv4_address_range_cidr = '10.0.0.0/16'
  region                  = 'is1'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |
| `ipv4_address_range_cidr` | string | yes | | replaces the subnet group |
| `region` | string | yes | | replaces the subnet group |

- `ipv4_address_range_cidr`: a private range that meets the conditions
  in the Networking Suite manual ("仕様").
- `region`: a region code, such as `is1`.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `srn` | string | SAKURA resource name; subnets take it as `subnet_group_srn` |

## Lifecycle

- **Update** changes the name and description in place.
- **Delete** removes the subnet group; one that is already gone counts
  as deleted. A group that still has subnets cannot be deleted.
- If the create request times out, the provider does not adopt a group
  (names need not be unique): check for a new subnet group before
  applying again.

## Import

The identifier is the ID at the end of the SRN
(`srnv1:sakura-is1:subnet-group:<ID>`):

```crn
import {
  to = sakura.networking_suite.SubnetGroup 'main'
  id = '113700000500'
}

let main = sakura.networking_suite.SubnetGroup {
  name                    = 'main'
  ipv4_address_range_cidr = '10.0.0.0/16'
  region                  = 'is1'
}
```
