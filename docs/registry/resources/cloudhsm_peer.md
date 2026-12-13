# sakura.cloudhsm.Peer

Pairs the local router of a [CloudHSM](cloudhsm_cloudhsm.md) with
another local router, so that servers behind that router reach the HSM.

## Example

```crn
let hsm = sakura.cloudhsm.CloudHSM {
  name                 = 'app-hsm'
  ipv4_network_address = '192.168.100.0'
  ipv4_prefix_length   = 24
}

let office = sakura.cloudhsm.Peer {
  cloudhsm_id = hsm.cloudhsm_id
  router_id   = '113700000999'
  secret_key  = secret(env('CLOUDHSM_PEER_SECRET'))
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `cloudhsm_id` | string | yes | | replace |
| `router_id` | string | yes | | replace |
| `secret_key` | string | yes | | replace |

`router_id` is the resource ID of your local router, and `secret_key`
is that router's pairing secret. The provider does not manage local
routers (IaaS is out of scope for now, see
[ADR 0011](https://github.com/tokuhirom/carina-provider-sakura/blob/main/docs/adr/0011-no-iaas-for-now.md)).
`secret_key` is write-only: it is never read back, so write it with
`secret(...)`.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `enabled` | bool | Whether the pairing is enabled |

## Lifecycle

- Every argument replaces the peer.
- **Delete** removes the pairing; one that is already gone counts as
  deleted.
- If the create request times out, the provider looks the peer up by
  its router ID.

## Import

The identifier is `<cloudhsm_id>/<router_id>`:

```crn
import {
  to = sakura.cloudhsm.Peer 'office'
  id = '113700000300/113700000999'
}

let office = sakura.cloudhsm.Peer {
  cloudhsm_id = '113700000300'
  router_id   = '113700000999'
  secret_key  = secret(env('CLOUDHSM_PEER_SECRET'))
}
```
