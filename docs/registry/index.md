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

EventBus runs a process (a notification, a SimpleMQ message or an
autoscale action) on a schedule or when an event matches.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.eventbus.ProcessConfiguration](resources/eventbus_process_configuration.md) | What runs, and the credentials it uses |
| [sakura.eventbus.Schedule](resources/eventbus_schedule.md) | When a process runs periodically |
| [sakura.eventbus.Trigger](resources/eventbus_trigger.md) | Which events run a process |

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

The provider will read the same settings as the SAKURA Cloud SDKs:

| Variable | Meaning |
| -------- | ------- |
| `SAKURA_SERVICE_PRINCIPAL_ID` | ID of the service principal |
| `SAKURA_SERVICE_PRINCIPAL_KEY_KID` | Key ID (`kid`) of the service principal key |
| `SAKURA_PRIVATE_KEY` | The key's RSA private key, PEM encoded |
| `SAKURA_PRIVATE_KEY_PATH` | Path to the private key file, instead of `SAKURA_PRIVATE_KEY` |
| `SAKURA_TOKEN_ENDPOINT` | Token endpoint override (optional) |

It will also read your SAKURA Cloud profile, the same file usacloud and
Terraform use, so a service principal key configured there needs no
extra setup:

```yaml
# ~/.config/sakura/default/config.yaml (select another profile with
# SAKURA_PROFILE, or with ~/.config/sakura/current)
version: 1
credentials:
  service_principal_id: "113700000000"
  service_principal_key_kid: "<kid>"
  private_key_path: /path/to/private-key.pem
```

Environment variables take precedence over the profile. A profile that
holds only an API key (`access_token`) is rejected; create a service
principal key. See the
[profile specification](https://github.com/sacloud/guide/blob/main/profile/README.md).

These settings take effect once Carina can pass SAKURA Cloud
credentials to providers (see the status note above). Carina does not
pass environment variables to third-party providers today, so setting
them has no effect yet.

## Endpoints

| API | Default endpoint | Override variable |
| --- | ---------------- | ----------------- |
| Security Control | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/securitycontrol/1.0` | `SAKURA_ENDPOINTS_SECURITY_CONTROL` |
| SimpleMQ queues | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_SIMPLE_MQ_QUEUE` |
| KMS | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_KMS` |
| Secret Manager | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_SECRETMANAGER` |
| Simple Notification | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_SIMPLE_NOTIFICATION` |
| EventBus | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_EVENTBUS` |

The override variables are honoured only when the provider runs
outside Carina (its tests). Carina passes no environment variables to
third-party providers and limits the component to
`secure.sakura.ad.jp`, so an override has no effect under `carina`
yet.

The provider block has no attributes yet.
