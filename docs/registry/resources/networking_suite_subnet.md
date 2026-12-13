# sakura.networking_suite.Subnet

A Networking Suite subnet: a zone's part of a
[subnet group](networking_suite_subnet_group.md)'s address range.
[Addresses](networking_suite_address.md) are reserved in it.

## Example

```crn
let main = sakura.networking_suite.SubnetGroup {
  name                    = 'main'
  ipv4_address_range_cidr = '10.0.0.0/16'
  region                  = 'is1'
}

let app = sakura.networking_suite.Subnet {
  name                    = 'app'
  subnet_group_srn        = main.srn
  ipv4_address_range_cidr = '10.0.1.0/24'
  zone                    = 'is1c'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |
| `subnet_group_srn` | string | yes | | replaces the subnet |
| `ipv4_address_range_cidr` | string | yes | | replaces the subnet |
| `zone` | string | yes | | replaces the subnet |

- `ipv4_address_range_cidr`: inside the subnet group's range, not
  overlapping its other subnets.
- `zone`: a zone of the subnet group's region, such as `is1c`.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `srn` | string | SAKURA resource name; addresses take it as `subnet_srn` |

## Lifecycle

- **Update** changes the name and description in place.
- **Delete** removes the subnet; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt a
  subnet: check the subnet group for a new subnet before applying
  again.

## Import

The identifier is the ID at the end of the SRN
(`srnv1:sakura-is1c:subnet:<ID>`):

```crn
import {
  to = sakura.networking_suite.Subnet 'app'
  id = '113700000501'
}

let app = sakura.networking_suite.Subnet {
  name                    = 'app'
  subnet_group_srn        = 'srnv1:sakura-is1:subnet-group:113700000500'
  ipv4_address_range_cidr = '10.0.1.0/24'
  zone                    = 'is1c'
}
```
