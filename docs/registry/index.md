# SAKURA Cloud provider

The `sakura` provider manages [SAKURA Cloud](https://cloud.sakura.ad.jp/)
resources with [Carina](https://github.com/carina-rs/carina).

> **Status: pre-release.** The resource logic and authentication are
> tested against [sakumock](https://github.com/sacloud/sakumock),
> including inside Carina's plugin host.

## Resources

Security Control (セキュリティコントロール) finds security problems in a
project and can act on them.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.security_control.Activation](resources/security_control_activation.md) | Turning Security Control on for the project |
| [sakura.security_control.EvaluationRule](resources/security_control_evaluation_rule.md) | Which checks run, and on what |
| [sakura.security_control.AutomatedAction](resources/security_control_automated_action.md) | Notifications or workflow runs triggered by findings |

SimpleMQ (シンプルMQ) is a managed message queue.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.simple_mq.Queue](resources/simple_mq_queue.md) | A message queue and its delivery settings |

KMS (鍵管理) holds encryption keys, and Secret Manager
(シークレットマネージャ) stores secrets encrypted with them.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.kms.Key](resources/kms_key.md) | An encryption key and whether it can be used |
| [sakura.secret_manager.Vault](resources/secret_manager_vault.md) | A vault for secrets, encrypted with a KMS key |
| [sakura.secret_manager.Secret](resources/secret_manager_secret.md) | A secret in a vault, and its current value |

Simple Notification (シンプル通知) sends notifications by email or
webhook.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.simple_notification.Destination](resources/simple_notification_destination.md) | An email address or webhook URL |
| [sakura.simple_notification.Group](resources/simple_notification_group.md) | The destinations a notification is sent to |
| [sakura.simple_notification.Routing](resources/simple_notification_routing.md) | Which notifications of a service reach a group |

## Installing

Install a release from
[GitHub releases](https://github.com/tokuhirom/carina-provider-sakura/releases):

```crn
provider sakura {
  source  = 'github.com/tokuhirom/carina-provider-sakura'
  version = '~0.1'
}
```

Then run `carina init`. It asks you to allow the provider's network
access (`secure.sakura.ad.jp`); in CI, pass
`--accept-egress github.com/tokuhirom/carina-provider-sakura` instead.
`carina-providers.lock` records the exact release and checksum, and
`carina init --upgrade` moves to the newest release that matches
`version`. Releases require Carina v0.18.0.

To use an unreleased build, build the component from source and point
`source` at it:

```bash
mise install
mise run wasm
```

```crn
provider sakura {
  source = 'file:///path/to/carina-provider-sakura/target/wasm32-wasip2/release/carina-provider-sakura.wasm'
}
```

## Authentication

The provider supports **service principal keys only**. API keys (access
token and secret) are not supported. A service principal key is used
wherever SAKURA Cloud documentation says an API key works.

Give the key to the provider block with `env()`:

```crn
provider sakura {
  source                    = 'github.com/tokuhirom/carina-provider-sakura'
  version                   = '~0.1'
  service_principal_id      = env('SAKURA_SERVICE_PRINCIPAL_ID')
  service_principal_key_kid = env('SAKURA_SERVICE_PRINCIPAL_KEY_KID')
  private_key               = env('SAKURA_PRIVATE_KEY')
}
```

| Attribute | Meaning |
| --------- | ------- |
| `service_principal_id` | ID of the service principal |
| `service_principal_key_kid` | Key ID (`kid`) of the service principal key |
| `private_key` | The key's RSA private key, PEM encoded (PKCS#8 or PKCS#1) |

Set all three or none. Without them `carina validate` and `carina plan`
with no state still work, and the first API call fails with an error
naming these attributes. `env()` fails when its variable is unset, so
keep the variables set (or run through `carina-sakura`) whenever the
block uses them.

### Using your SAKURA Cloud profile: `carina-sakura`

`carina-sakura` runs `carina` with the key taken from the same places as
usacloud, Terraform and the SAKURA Cloud SDKs, and exports it as the three
variables above. Every argument goes to `carina` unchanged:

```bash
carina-sakura plan
carina-sakura apply
SAKURA_PROFILE=staging carina-sakura plan
```

It looks, field by field, at:

1. `SAKURA_SERVICE_PRINCIPAL_ID`, `SAKURA_SERVICE_PRINCIPAL_KEY_KID`,
   `SAKURA_PRIVATE_KEY` or `SAKURA_PRIVATE_KEY_PATH`.
2. The selected SAKURA Cloud profile: `SAKURA_PROFILE`, else the name in
   `~/.config/sakura/current`, else `default`.

```yaml
# ~/.config/sakura/default/config.yaml
version: 1
credentials:
  service_principal_id: "113700000000"
  service_principal_key_kid: "<kid>"
  private_key_path: /path/to/private-key.pem
```

The profile directory can be moved with `SAKURA_PROFILE_DIR`, and v0
profiles (`~/.usacloud/<name>/config.json`) are read too. A profile that
holds only an API key is rejected. See the
[profile specification](https://github.com/sacloud/guide/blob/main/profile/README.md).
Set `CARINA_BIN` to run a `carina` that is not on `PATH`.

Install it from a release (`carina-sakura-<version>-<target>.tar.gz` on
[GitHub releases](https://github.com/tokuhirom/carina-provider-sakura/releases))
or from source:

```bash
cargo install --git https://github.com/tokuhirom/carina-provider-sakura carina-sakura
```

> **Warning.** Carina does not hide provider block values yet:
> `carina plan --json` and saved plan files contain the private key in
> plain text (the normal `carina plan` output does not). Do not share or
> commit them. Carina plans to protect these values.

## Endpoints

| API | Default endpoint | Override variable |
| --- | ---------------- | ----------------- |
| Security Control | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/securitycontrol/1.0` | `SAKURA_ENDPOINTS_SECURITY_CONTROL` |
| SimpleMQ queues | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_SIMPLE_MQ_QUEUE` |
| KMS | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_KMS` |
| Secret Manager | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_SECRETMANAGER` |
| Simple Notification | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_SIMPLE_NOTIFICATION` |

The override variables are honoured only when the provider runs
outside Carina (its tests). Carina passes no environment variables to
third-party providers and limits the component to
`secure.sakura.ad.jp`, so an override has no effect under `carina`
yet.

The provider block's only attributes are the credentials above.
