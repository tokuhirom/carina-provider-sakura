# sakura.apigw.Oidc

API Gateway OIDC settings: an OpenID Connect identity provider. A
[service](apigw_service.md) with `authentication = 'oidc'` and this
`oidc_id` checks clients against it.

## Example

```crn
let main = sakura.apigw.Subscription {
  name    = 'main'
  plan_id = '00000000-0000-4000-8000-000000000001'
}

let idp = sakura.apigw.Oidc {
  name                   = 'corporate_idp'
  authentication_methods = ['accessToken']
  issuer                 = 'https://login.example.com'
  client_id              = 'carina-example'
  client_secret          = secret(env('OIDC_CLIENT_SECRET'))
  scopes                 = ['openid']
}

let internal = sakura.apigw.Service {
  subscription_id = main.subscription_id
  name            = 'internal'
  protocol        = 'https'
  host            = 'internal.example.com'
  port            = 443
  authentication  = 'oidc'
  oidc_id         = idp.oidc_id
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `authentication_methods` | list(string) | yes | | in place |
| `issuer` | string | yes | | in place |
| `client_id` | string | yes | | in place |
| `client_secret` | string (write-only) | yes | | in place |
| `scopes` | list(string) | no | | in place |
| `token_audiences` | list(string) | no | | in place |
| `hide_credentials` | bool | no | `false` | in place |
| `use_session` | bool | no | `false` | in place |

- `name`: letters, digits and underscores.
- `authentication_methods`: the OIDC flows to accept,
  `authorizationCodeFlow` and `accessToken`.
- `issuer`: the identity provider's issuer URL. `client_id` and
  `client_secret`: the client registered there.
- `client_secret` is never read back. Write it with `secret(...)`, for
  example `secret(env('OIDC_CLIENT_SECRET'))`.
- `token_audiences`: values the token's `aud` claim must contain.
- `hide_credentials`: keep the credentials from the upstream service.
- `use_session`: let API Gateway keep the credentials as a session.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `oidc_id` | string | OIDC settings ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Update** sends the whole settings with `PUT`, client secret
  included. Carina re-sends the secret with every change.
- **Delete** removes the settings; ones that are already gone count as
  deleted. Settings that a service still uses cannot be deleted.
- If the create request times out, the provider adopts the settings
  when exactly one has the requested name.

## Import

The identifier is the OIDC settings ID:

```crn
import {
  to = sakura.apigw.Oidc 'idp'
  id = 'b69f7bfe-1d8f-48bb-8b85-b47359366e48'
}

let idp = sakura.apigw.Oidc {
  name                   = 'corporate_idp'
  authentication_methods = ['accessToken']
  issuer                 = 'https://login.example.com'
  client_id              = 'carina-example'
  client_secret          = secret(env('OIDC_CLIENT_SECRET'))
}
```
