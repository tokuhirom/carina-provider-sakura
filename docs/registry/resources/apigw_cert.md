# sakura.apigw.Cert

An API Gateway certificate: a TLS certificate and key that
[custom domains](apigw_domain.md) are served with.

## Example

```crn
let api_cert = sakura.apigw.Cert {
  name = 'api-cert'

  rsa = {
    cert = secret(env('APIGW_TLS_CERT'))
    key  = secret(env('APIGW_TLS_KEY'))
  }
}
```

Carina has no function that reads a file, so pass the PEM through the
environment, for example
`APIGW_TLS_CERT="$(cat fullchain.pem)" APIGW_TLS_KEY="$(cat key.pem)" carina-sakura apply`.

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | replaces the certificate |
| `rsa` | `{ cert, key }` | one of `rsa` and `ecdsa` | | in place, see below |
| `ecdsa` | `{ cert, key }` | one of `rsa` and `ecdsa` | | in place, see below |

- `name`: letters, digits, hyphens, underscores and periods.
- `cert` is the certificate chain and `key` the private key, both in
  PEM. They are write-only: write them with `secret(...)`. They are never
  read back, so a change made outside Carina is not detected.

Certificates issued automatically by SAKURA Cloud (ACME) are not
supported yet.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `certificate_id` | string | Certificate ID assigned by SAKURA Cloud |
| `rsa_expired_at` | string | When the RSA certificate expires (RFC 3339) |
| `ecdsa_expired_at` | string | When the ECDSA certificate expires (RFC 3339) |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** uploads the changed pairs. A pair can be added or replaced
  but not removed, because the API merges uploaded pairs into the stored
  certificate: removing `rsa` or `ecdsa` fails. Replace the certificate
  to remove a pair.
- **Delete** removes the certificate; one that is already gone counts as
  deleted. SAKURA Cloud refuses while a domain uses it.
- If the create request times out, the provider adopts the certificate
  with the requested name, if there is one.

## Import

The identifier is the certificate ID. After an import, the next apply
uploads the pairs again, because they cannot be read:

```crn
import {
  to = sakura.apigw.Cert 'api_cert'
  id = '1183b70d-70af-4e49-8af5-2a629b5c1b30'
}

let api_cert = sakura.apigw.Cert {
  name = 'api-cert'

  rsa = {
    cert = secret(env('APIGW_TLS_CERT'))
    key  = secret(env('APIGW_TLS_KEY'))
  }
}
```
