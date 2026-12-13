# SAKURA Cloud tool conventions

SAKURA Cloud's own tools (usacloud / `skr`, terraform-provider-sakura,
sacloud-sdk-go, sakumock) share a set of conventions so that a user sets
things up once and every tool behaves the same. This provider should feel
like one of them. This page summarizes the conventions that matter here
and records where we follow them and where Carina's sandbox prevents it.

Sources (read 2026-12-13):

- [sacloud/guide](https://github.com/sacloud/guide), especially
  [`profile/README.md`](https://github.com/sacloud/guide/blob/main/profile/README.md)
  (profile v1 spec)
- [sacloud-sdk-go](https://github.com/sacloud/sacloud-sdk-go)
  `common/saclient` (`parameter.go`, `profile.go`, `rfc7523.go`), the
  reference implementation the guide points to

## 1. One shared configuration: profiles

- A profile is `<dir>/<name>/config.yaml` (v1). `<dir>` is
  `SAKURA_PROFILE_DIR`, else `$XDG_CONFIG_HOME/sakura`, else
  `~/.config/sakura`. The Go SDK also reads `SAKURACLOUD_PROFILE_DIR`,
  `USACLOUD_PROFILE_DIR` and the v0 directory `~/.usacloud`.
- `<dir>/current` names the current profile; the default name is
  `default`. `SAKURA_PROFILE` (or a tool's own setting) selects another.
- Sections every API tool must support: `credentials` and `endpoints`.
  Each tool or SDK may add its own section (`cli`, `sacloud-sdk-go`,
  `sacloud-sdk-java`, ...), named after the project.
- Every parameter is optional; tools fall back to their defaults.
- v0 (`config.json`, keys like `ServicePrincipalID`) is still what most
  tools read; v1 support is spreading.

## 2. Precedence

A tool's own explicit configuration beats environment variables, which
beat the profile, which beats the tool's default. For Terraform: `.tf`
file, then environment, then profile, then provider default. For
choosing the profile itself, sacloud-sdk-go uses a CLI flag, then
`SAKURA_PROFILE`, then the Terraform `profile` attribute, then `current`.

## 3. Environment variables

- The current prefix is `SAKURA_`: `SAKURA_SERVICE_PRINCIPAL_ID`,
  `SAKURA_SERVICE_PRINCIPAL_KEY_KID`, `SAKURA_PRIVATE_KEY`,
  `SAKURA_PRIVATE_KEY_PATH`, `SAKURA_TOKEN_ENDPOINT`, `SAKURA_PROFILE`,
  `SAKURA_PROFILE_DIR`, `SAKURA_ZONE`, ... `SAKURACLOUD_*` and
  `USACLOUD_*` are legacy names kept for compatibility.
- Per-service endpoint overrides are `SAKURA_ENDPOINTS_<SERVICE>`, the
  same keys as the profile's `endpoints` section in upper case
  (`SAKURA_ENDPOINTS_SECURITY_CONTROL`).

## 4. Authentication

- Two credential kinds: API keys (`access_token`, `access_token_secret`,
  HTTP Basic) and service principal keys (`service_principal_id`,
  `service_principal_key_kid`, `private_key` / `private_key_path`, a
  JWT exchanged for a bearer token per RFC 7523).
- When both are configured, the service principal key wins.
  `private_key` wins over `private_key_path`.
- SAKURA Cloud is moving users to service principal keys; anywhere an API
  key works, a service principal key works.

## 5. Service names and endpoints

- Services have stable snake_case keys, used in the profile's `endpoints`
  section and in `SAKURA_ENDPOINTS_*`: `security_control`, `iam`,
  `simple_notification`, `workflows`, `object_storage`, ... The list
  grows with each new service.
- `endpoints` exists for sakumock and test environments. Production users
  do not set it.

## 6. API definitions and testing

- Each service's OpenAPI document is published on the
  [API portal](https://manual.sakura.ad.jp/api/cloud/portal/);
  sacloud-sdk-go generates its `api/*` clients from them.
- [sakumock](https://github.com/sacloud/sakumock) emulates the APIs
  locally, and `sakumock env` prints the `SAKURA_*` variables (including
  `SAKURA_ENDPOINTS_*`) that point tools at it.

## How this provider follows them

| Convention | Status | Notes |
| ---------- | ------ | ----- |
| Service principal keys, RFC 7523, SDK's JWT claims and token caching | Followed | [ADR 0002](adr/0002-service-principal-keys-only.md), [ADR 0007](adr/0007-credentials-through-provider-block.md). The component signs and exchanges; the token is cached and refreshed. |
| Service principal key preferred; API keys refused with a clear message | Followed | We go further than the guide and never use API keys. `carina-sakura` rejects API-key-only profiles. |
| Read credentials from `SAKURA_*` environment variables | Followed, through `env()` | The component sees no variables; the provider block reads `SAKURA_SERVICE_PRINCIPAL_ID`, `SAKURA_SERVICE_PRINCIPAL_KEY_KID` and `SAKURA_PRIVATE_KEY` with `env()`. `carina-sakura` also honours `SAKURA_PRIVATE_KEY_PATH`. |
| Read credentials from profiles (v1, then v0), selected by `SAKURA_PROFILE` / `current` | Followed, through `carina-sakura` | The wrapper reads the profile like sacloud-sdk-go and exports the variables (ADR 0007). Host-side reading ([ADR 0006](adr/0006-credentials-from-sakura-profiles.md)) stays a long-term proposal. |
| Precedence: explicit config, environment, profile, default | Followed | Provider block, then `SAKURA_*` variables field by field, then the profile. |
| Provider block attribute names | Follow the profile keys | `service_principal_id`, `service_principal_key_kid`, `private_key`. `private_key_path` is not an attribute: the component cannot read files, so the wrapper reads it. |
| `SAKURA_ENDPOINTS_<SERVICE>` and profile `endpoints` | Native tests only | Under Carina the variables do not reach the component and egress is fixed to `secure.sakura.ad.jp`. |
| Snake_case service keys | Followed | Client modules and endpoint variables use the guide's keys. Resource prefixes use terraform-provider-sakura's service names, which differ for some services (`simple_mq`, `secret_manager`); see [ADR 0007](adr/0007-name-resources-after-terraform.md). |
| OpenAPI from the portal, generated clients | Followed | `openapi/` and `xtask` ([ADR 0003](adr/0003-generate-api-clients-in-repo.md)). |
| Verify with sakumock | Followed | Native tests and `e2e/` run against sakumock. |
| Tool-specific profile section | Not needed yet | If the provider ever needs its own settings in a profile, use a section named `carina-provider-sakura`. |

## When adding something

- Name client modules and endpoint variables with the guide's endpoint
  key, and resources after terraform-provider-sakura (ADR 0007).
- Look up a setting in sacloud-sdk-go `common/saclient` before inventing
  a name, and use the same name in the provider block, docs and errors.
- Prefer behaviour users already know from usacloud and Terraform over a
  Carina-specific scheme, unless the sandbox forces a difference; then
  document the difference here and in
  [feedback/carina.md](feedback/carina.md).
