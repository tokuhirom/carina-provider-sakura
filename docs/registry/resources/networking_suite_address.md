# sakura.networking_suite.Address

A Networking Suite address: an IPv4 address reserved in a
[subnet](networking_suite_subnet.md) for a service endpoint gateway.

## Example

```crn
let app = sakura.networking_suite.Subnet {
  name                    = 'app'
  subnet_group_srn        = 'srnv1:sakura-is1:subnet-group:113700000500'
  ipv4_address_range_cidr = '10.0.1.0/24'
  zone                    = 'is1c'
}

let gateway = sakura.networking_suite.Address {
  subnet_srn = app.srn
  ip_address = '10.0.1.10'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `subnet_srn` | string | yes | | replaces the address |
| `ip_address` | string | no | a free address | replaces the address |
| `address_type` | string | no | `'SERVICE_ENDPOINT_GATEWAY_ADDRESS'` | replaces the address |
| `ip_version` | string | no | `'IPv4'` | replaces the address |

- `ip_address`: leave it out to get a free address of the subnet; the
  attribute then reports it.
- `address_type` and `ip_version` have one value each today.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `srn` | string | SAKURA resource name of the address |
| `ip_address` | string | The reserved address |

## Lifecycle

- An address cannot be changed; any change replaces it.
- **Delete** releases the address; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt an
  address (addresses have no name): check the subnet before applying
  again.

## Import

The identifier is the ID at the end of the SRN
(`srnv1:sakura-is1c:address:<ID>`):

```crn
import {
  to = sakura.networking_suite.Address 'gateway'
  id = '113700000502'
}

let gateway = sakura.networking_suite.Address {
  subnet_srn = 'srnv1:sakura-is1c:subnet:113700000501'
}
```
