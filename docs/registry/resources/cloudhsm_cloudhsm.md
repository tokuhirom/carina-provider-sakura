# sakura.cloudhsm.CloudHSM

A CloudHSM: a partition on a hardware security module, reached from a
private network through a local router. Allow applications to use it
with [clients](cloudhsm_client.md), pair it with your own local routers
with [peers](cloudhsm_peer.md), and get the client software with a
[license](cloudhsm_license.md).

The provider manages CloudHSMs in the `is1b` zone only.

## Example

```crn
let hsm = sakura.cloudhsm.CloudHSM {
  name                 = 'app-hsm'
  description          = 'Keys for the app'
  tags                 = ['prod']
  ipv4_network_address = '192.168.100.0'
  ipv4_prefix_length   = 24
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |
| `tags` | list(string) | no | | in place |
| `ipv4_network_address` | string | yes | | in place |
| `ipv4_prefix_length` | int | yes | | in place |

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `cloudhsm_id` | string | CloudHSM ID assigned by SAKURA Cloud; clients and peers take it |
| `ipv4_address` | string | Address of the HSM in the network |
| `availability` | string | `precreate`, `available` or `discontinued` |
| `local_router_id` | string | ID of the local router the HSM is reached through |
| `partition_name` | string | Name of the partition on the HSM |
| `partition_id` | string | ID of the partition on the HSM |
| `server_certificate` | string | Server certificate of the HSM (PEM) |
| `created_at` | string | Creation time |

The local router's pairing secret is not an attribute: SAKURA Cloud
generates it, and attributes the provider fills in are stored in plain
text in the state. Read it in the control panel or with
`usacloud`/`skr` when you pair a router.

## Lifecycle

- **Update** changes every argument in place.
- **Delete** removes the CloudHSM, its clients and its peers. Deleting
  it loses the keys in its partition, so it is protected by default
  (`prevent_destroy`, see
  [ADR 0009](https://github.com/tokuhirom/carina-provider-sakura/blob/main/docs/adr/0009-prevent-destroy-by-default.md)).
  Set `lifecycle { prevent_destroy = false }` to allow it. A CloudHSM
  that is already gone counts as deleted.
- If the create request times out, the provider does not adopt a
  CloudHSM (names need not be unique): check for a new one before
  applying again.

## Import

The identifier is the CloudHSM ID:

```crn
import {
  to = sakura.cloudhsm.CloudHSM 'hsm'
  id = '113700000300'
}

let hsm = sakura.cloudhsm.CloudHSM {
  name                 = 'app-hsm'
  ipv4_network_address = '192.168.100.0'
  ipv4_prefix_length   = 24
}
```
