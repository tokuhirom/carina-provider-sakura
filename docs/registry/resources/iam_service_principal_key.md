# sakura.iam.ServicePrincipalKey

A key of an IAM [service principal](iam_service_principal.md), uploaded
from an RSA public key you hold. Tools sign in as the service principal
by signing a JWT with the matching private key; `carina-sakura` does
this from a SAKURA profile.

The private key never reaches SAKURA Cloud, Carina or the state: create
the key pair yourself and give the provider only the public half. Keys
that SAKURA Cloud generates for you are not supported, because the
provider would have to store the private key in the state.

The Terraform provider has no such resource.

## Example

```crn
let deployer = sakura.iam.ServicePrincipal {
  name       = 'deployer'
  project_id = '100000000002'
}

let deployer_key = sakura.iam.ServicePrincipalKey {
  service_principal_id = deployer.service_principal_id
  public_key           = '-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA...
-----END PUBLIC KEY-----
'
}
```

Create the key pair with, for example:

```bash
openssl genrsa -out deployer.pem 2048
openssl rsa -in deployer.pem -pubout -out deployer.pub
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `service_principal_id` | string | yes | | replaces the key |
| `public_key` | string | yes | | replaces the key |
| `enabled` | bool | no | `true` | in place |

- `public_key`: an RSA public key in PEM format
  (`-----BEGIN PUBLIC KEY-----`).
- `enabled`: whether the key can be used to sign in. Disabling a key is
  a quick way to revoke it without deleting it.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `key_id` | string | Key ID assigned by SAKURA Cloud (a UUID) |
| `kid` | string | Key ID to put in the `kid` header of JWTs signed with the key |
| `created_at` | string | Creation time (RFC 3339) |
| `key_expires_at` | string | Expiry time of the key (RFC 3339), when it has one |

## Lifecycle

- **Create** uploads the public key. With `enabled = false` the key is
  disabled right after the upload.
- **Delete** removes the key. A key that is already gone counts as
  deleted.
- To rotate a key, add a new key resource, switch your tools to it, then
  remove the old one.
- If the upload request times out, the provider does not adopt a key:
  it reports that nothing was created and names the service principal
  whose keys to check.

## Import

The identifier is `<service_principal_id>/<key_id>`:

```crn
import {
  to = sakura.iam.ServicePrincipalKey 'deployer_key'
  id = '100000000004/3fa85f64-5717-4562-b3fc-2c963f66afa6'
}

let deployer_key = sakura.iam.ServicePrincipalKey {
  service_principal_id = '100000000004'
  public_key           = '-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA...
-----END PUBLIC KEY-----
'
}
```
