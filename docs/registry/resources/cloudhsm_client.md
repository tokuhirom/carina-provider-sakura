# sakura.cloudhsm.Client

A client of a [CloudHSM](cloudhsm_cloudhsm.md): a certificate that is
allowed to use it.

## Example

```crn
let hsm = sakura.cloudhsm.CloudHSM {
  name                 = 'app-hsm'
  ipv4_network_address = '192.168.100.0'
  ipv4_prefix_length   = 24
}

let app = sakura.cloudhsm.Client {
  cloudhsm_id = hsm.cloudhsm_id
  name        = 'app'
  certificate = env('CLOUDHSM_CLIENT_CERT')
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `cloudhsm_id` | string | yes | | replace |
| `name` | string | yes | | in place |
| `certificate` | string | yes | | replace |

`certificate` is the client's certificate in PEM. It is public, so it
is a plain string.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `client_id` | string | Client ID assigned by SAKURA Cloud |
| `availability` | string | `precreate`, `available` or `discontinued` |

## Lifecycle

- **Update** changes the name in place; another CloudHSM or certificate
  replaces the client.
- **Delete** removes the client; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt a client
  (names need not be unique): check for a new one before applying again.

## Import

The identifier is `<cloudhsm_id>/<client_id>`:

```crn
import {
  to = sakura.cloudhsm.Client 'app'
  id = '113700000300/113700000301'
}

let app = sakura.cloudhsm.Client {
  cloudhsm_id = '113700000300'
  name        = 'app'
  certificate = env('CLOUDHSM_CLIENT_CERT')
}
```
