# ADR 0002: Authenticate with service principal keys only

- Status: Accepted; amended by [ADR 0006](0006-credentials-from-sakura-profiles.md) and [ADR 0007](0007-credentials-through-provider-block.md)
- Date: 2026-12-13

## Context

SAKURA Cloud accepts two kinds of credentials:

- **API keys**: an access token and access token secret sent as HTTP
  Basic auth on every request.
- **Service principal keys**: an RSA key pair registered for a service
  principal. The client signs a short-lived JWT with the private key and
  exchanges it for a temporary bearer token (RFC 7523, JWT Bearer Grant),
  then sends `Authorization: Bearer <token>` until the token expires.

Every API that accepts API keys also accepts service principal keys, even
where an API's OpenAPI document only declares `BasicAuth` (Security
Control is one such API). SAKURA Internet is steering users towards
service principal keys.

Carina's plugin SDK supports neither scheme yet (see `docs/design.md`),
so whichever we pick needs an upstream change. Supporting both would
double that change and the provider's configuration surface.

## Decision

Support service principal keys only. Do not implement API key (Basic)
authentication.

Follow the official Go SDK
([sacloud-sdk-go `common/saclient`](https://github.com/sacloud/sacloud-sdk-go/tree/main/common/saclient),
`authorization.go` and `rfc7523.go`) for the protocol and configuration:

| Setting | Environment variable | Notes |
| ------- | -------------------- | ----- |
| Service principal ID | `SAKURA_SERVICE_PRINCIPAL_ID` | JWT `iss` and `sub` |
| Key ID | `SAKURA_SERVICE_PRINCIPAL_KEY_KID` | JWT header `kid` |
| Private key | `SAKURA_PRIVATE_KEY` (PEM) or `SAKURA_PRIVATE_KEY_PATH` | RSA, signs with RS256 |
| Token endpoint | `SAKURA_TOKEN_ENDPOINT` | Default `https://secure.sakura.ad.jp/cloud/api/iam/1.0/service-principals/oauth2/token`; also the JWT `aud` |

The JWT carries `iss`, `sub`, `aud`, `iat`, `nbf` (iat − 60 s) and `exp`
(iat + 600 s). It is posted as
`grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer&assertion=<jwt>`
(`application/x-www-form-urlencoded`). The response carries
`access_token`, `token_type` and `expires_in`; the SDK treats a token as
expired 30 s early and caches it per (endpoint, principal, kid, public key).

The legacy `SAKURACLOUD_*` variable names are out of scope. SAKURA Cloud
profiles (`SAKURA_PROFILE`, `~/.config/sakura`) were out of scope here and
are now covered by [ADR 0006](0006-credentials-from-sakura-profiles.md).

## Consequences

- The upstream Carina change is about bearer tokens obtained from a
  private key, not Basic credentials. The preferred shape is
  host-resolved credentials, like Carina's AWS world: the host reads the
  service principal settings, performs the token exchange, caches and
  refreshes the token, and hands the provider only a registered bearer
  token. The provider then never holds the private key. The alternative,
  doing the exchange inside the component, would need the private key and
  the token registered as protected material and a way to send the
  unauthenticated token request; it is the fallback if the host-resolved
  form is rejected upstream.
- Credentials stay entirely inside the `Transport`. API clients and
  resources are unchanged.
- sakumock's IAM service implements the token endpoint, so the exchange
  can be tested locally once it is implemented.
- Users who only have API keys must create a service principal key.
