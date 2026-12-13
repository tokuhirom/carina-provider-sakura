# sakura.apigw.Domain

An API Gateway custom domain: a host name that [routes](apigw_route.md)
can list in `hosts`, served with a [certificate](apigw_cert.md).

## Example

```crn
let api_cert = sakura.apigw.Cert {
  name = 'api-cert'

  rsa = {
    cert = secret(env('APIGW_TLS_CERT'))
    key  = secret(env('APIGW_TLS_KEY'))
  }
}

let api_domain = sakura.apigw.Domain {
  domain_name    = 'api.example.com'
  certificate_id = api_cert.certificate_id
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `domain_name` | string | yes | | replaces the domain |
| `certificate_id` | string | no | none | in place |

- `domain_name`: a domain name in lower case. IP addresses and
  wildcards are not accepted.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `domain_id` | string | Domain ID assigned by SAKURA Cloud |
| `certificate_name` | string | Name of the certificate |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** points the domain at another certificate, or at none.
- **Delete** removes the domain; one that is already gone counts as
  deleted. SAKURA Cloud refuses while a route lists it in `hosts`.
- If the create request times out, the provider adopts the domain with
  the requested name, if there is one.

## Import

The identifier is the domain ID:

```crn
import {
  to = sakura.apigw.Domain 'api_domain'
  id = '6a1f0e2d-3c4b-4a59-8e7f-1a2b3c4d5e6f'
}

let api_domain = sakura.apigw.Domain {
  domain_name = 'api.example.com'
}
```
