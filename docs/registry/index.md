# SAKURA Cloud provider

The `sakura` provider manages [SAKURA Cloud](https://cloud.sakura.ad.jp/)
resources with [Carina](https://github.com/carina-rs/carina).

> **Status: pre-release.** The provider cannot authenticate to SAKURA
> Cloud from Carina yet, because Carina has no way to pass SAKURA Cloud
> credentials to a provider. Until that is supported, every API call
> fails with an error that says so. The resource logic is tested against
> [sakumock](https://github.com/sacloud/sakumock).

## Resources

Security Control (セキュリティコントロール) finds security problems in a
project and can act on them.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.security_control.Activation](resources/security_control_activation.md) | Turning Security Control on for the project |
| [sakura.security_control.EvaluationRule](resources/security_control_evaluation_rule.md) | Which checks run, and on what |
| [sakura.security_control.AutomatedAction](resources/security_control_automated_action.md) | Notifications or workflow runs triggered by findings |

## Installing

Build the component from source and point a `provider` block at it:

```bash
mise install
mise run wasm
```

```crn
provider sakura {
  source = 'file:///path/to/carina-provider-sakura/target/wasm32-wasip2/release/carina-provider-sakura.wasm'
}
```

Then run `carina init`. Once releases are published, use
`source = 'github.com/tokuhirom/carina-provider-sakura'` with a `version`
constraint instead.

## Authentication

The provider supports **service principal keys only**. API keys (access
token and secret) are not supported. A service principal key is used
wherever SAKURA Cloud documentation says an API key works.

The provider will read the same settings as the SAKURA Cloud SDKs:

| Variable | Meaning |
| -------- | ------- |
| `SAKURA_SERVICE_PRINCIPAL_ID` | ID of the service principal |
| `SAKURA_SERVICE_PRINCIPAL_KEY_KID` | Key ID (`kid`) of the service principal key |
| `SAKURA_PRIVATE_KEY` | The key's RSA private key, PEM encoded |
| `SAKURA_PRIVATE_KEY_PATH` | Path to the private key file, instead of `SAKURA_PRIVATE_KEY` |
| `SAKURA_TOKEN_ENDPOINT` | Token endpoint override (optional) |

These settings take effect once Carina can pass SAKURA Cloud
credentials to providers (see the status note above). Carina does not
pass environment variables to third-party providers today, so setting
them has no effect yet.

## Endpoints

| API | Default endpoint | Override variable |
| --- | ---------------- | ----------------- |
| Security Control | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/securitycontrol/1.0` | `SAKURA_ENDPOINTS_SECURITY_CONTROL` |

The override variables are honoured only when the provider runs
outside Carina (its tests). Carina passes no environment variables to
third-party providers and limits the component to
`secure.sakura.ad.jp`, so an override has no effect under `carina`
yet.

The provider block has no attributes yet.
