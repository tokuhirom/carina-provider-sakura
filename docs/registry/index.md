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

EventBus runs a process (a notification, a SimpleMQ message or an
autoscale action) on a schedule or when an event matches.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.eventbus.ProcessConfiguration](resources/eventbus_process_configuration.md) | What runs, and the credentials it uses |
| [sakura.eventbus.Schedule](resources/eventbus_schedule.md) | When a process runs periodically |
| [sakura.eventbus.Trigger](resources/eventbus_trigger.md) | Which events run a process |

IAM organizes projects and controls who can use them. Service
principals are the identities tools such as `carina-sakura` sign in as.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.iam.Folder](resources/iam_folder.md) | A folder of projects and folders |
| [sakura.iam.Project](resources/iam_project.md) | A project and the folder it is in |
| [sakura.iam.Group](resources/iam_group.md) | A group of users |
| [sakura.iam.GroupMembership](resources/iam_group_membership.md) | The users in a group |
| [sakura.iam.ServicePrincipal](resources/iam_service_principal.md) | A non-human identity in a project |
| [sakura.iam.ServicePrincipalKey](resources/iam_service_principal_key.md) | A public key a service principal signs in with |
| [sakura.iam.Policy](resources/iam_policy.md) | Who holds which IAM roles on a project, folder or the organization |
| [sakura.iam.OrganizationIdPolicy](resources/iam_organization_id_policy.md) | Who holds the organization's ID roles |

Object Storage stores objects in buckets per site, reachable with
S3-compatible tools.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.object_storage.Bucket](resources/object_storage_bucket.md) | A bucket in a site |
| [sakura.object_storage.BucketEncryptionConfig](resources/object_storage_bucket_encryption_config.md) | Encryption of a bucket with a KMS key |
| [sakura.object_storage.BucketReplicationConfig](resources/object_storage_bucket_replication_config.md) | Replication of a bucket to another site |
| [sakura.object_storage.Permission](resources/object_storage_permission.md) | Which buckets a permission's access keys can use |

API Gateway publishes backends as managed HTTP APIs.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.apigw.Subscription](resources/apigw_subscription.md) | A subscription to a plan |
| [sakura.apigw.Service](resources/apigw_service.md) | A backend and its CORS settings |
| [sakura.apigw.Route](resources/apigw_route.md) | Which requests reach a service |
| [sakura.apigw.Group](resources/apigw_group.md) | Users that may call a route |
| [sakura.apigw.User](resources/apigw_user.md) | A client, its credentials and groups |
| [sakura.apigw.Domain](resources/apigw_domain.md) | A custom domain and its certificate |
| [sakura.apigw.Cert](resources/apigw_cert.md) | An uploaded TLS certificate |
| [sakura.apigw.Oidc](resources/apigw_oidc.md) | An OpenID Connect provider that services authenticate clients with |

Monitoring Suite stores and routes logs, metrics and traces.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.monitoring_suite.LogStorage](resources/monitoring_suite_log_storage.md) | Where logs are kept, and for how long |
| [sakura.monitoring_suite.MetricStorage](resources/monitoring_suite_metric_storage.md) | Where metrics are kept |
| [sakura.monitoring_suite.TraceStorage](resources/monitoring_suite_trace_storage.md) | Where traces are kept, and for how long |
| [sakura.monitoring_suite.LogRouting](resources/monitoring_suite_log_routing.md) | Which service's logs go to a log storage |
| [sakura.monitoring_suite.MetricRouting](resources/monitoring_suite_metric_routing.md) | Which service's metrics go to a metric storage |
| [sakura.monitoring_suite.AlertProject](resources/monitoring_suite_alert_project.md) | Holds alert rules, notification targets and routings |
| [sakura.monitoring_suite.AlertRule](resources/monitoring_suite_alert_rule.md) | A PromQL query with warning and critical thresholds |
| [sakura.monitoring_suite.AlertLogMeasureRule](resources/monitoring_suite_alert_log_measure_rule.md) | Counts matching logs into a metric storage |
| [sakura.monitoring_suite.AlertNotificationTarget](resources/monitoring_suite_alert_notification_target.md) | Where alerts are sent |
| [sakura.monitoring_suite.AlertNotificationRouting](resources/monitoring_suite_alert_notification_routing.md) | Which alerts go to a notification target |
| [sakura.monitoring_suite.Dashboard](resources/monitoring_suite_dashboard.md) | A dashboard's name and description |

CloudHSM provides hardware security module partitions.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.cloudhsm.CloudHSM](resources/cloudhsm_cloudhsm.md) | An HSM partition and its network |
| [sakura.cloudhsm.Client](resources/cloudhsm_client.md) | A certificate allowed to use a CloudHSM |
| [sakura.cloudhsm.Peer](resources/cloudhsm_peer.md) | Pairs a CloudHSM with your local router |
| [sakura.cloudhsm.License](resources/cloudhsm_license.md) | A license for the client software |

Networking Suite reserves private address ranges for SAKURA Cloud
services (such as service endpoint gateways).

| Resource | What it manages |
| -------- | --------------- |
| [sakura.networking_suite.SubnetGroup](resources/networking_suite_subnet_group.md) | A region's IPv4 address range |
| [sakura.networking_suite.Subnet](resources/networking_suite_subnet.md) | A zone's part of a subnet group |
| [sakura.networking_suite.Address](resources/networking_suite_address.md) | An address reserved in a subnet |

Add-on provides Azure-based services, each deployed as an Azure resource
group. Creating one waits for its deployment, which can take minutes.

| Resource | What it manages |
| -------- | --------------- |
| [sakura.addon.Ai](resources/addon_ai.md) | An AI service (Azure AI Services) |
| [sakura.addon.Datalake](resources/addon_datalake.md) | A data lake (Azure Data Lake Storage) |
| [sakura.addon.Dwh](resources/addon_dwh.md) | A data warehouse |
| [sakura.addon.Etl](resources/addon_etl.md) | A data ETL service |
| [sakura.addon.Query](resources/addon_query.md) | A query service |
| [sakura.addon.Search](resources/addon_search.md) | A search service (Azure AI Search) |
| [sakura.addon.Streaming](resources/addon_streaming.md) | A streaming service (Azure Stream Analytics) |
| [sakura.addon.Cdn](resources/addon_cdn.md) | A CDN in front of an origin (Azure Front Door) |
| [sakura.addon.Ddos](resources/addon_ddos.md) | DDoS protection in front of an origin (Azure Front Door) |
| [sakura.addon.Waf](resources/addon_waf.md) | A WAF in front of an origin (Azure Front Door) |

## Installing

Install a release from
[GitHub releases](https://github.com/tokuhirom/carina-provider-sakura/releases):

```crn
provider sakura {
  source  = 'github.com/tokuhirom/carina-provider-sakura'
  version = '~0.5'
}
```

Then run `carina init`. It asks you to allow the provider's network
access (`secure.sakura.ad.jp`) and to let it read the access token from
`SAKURA_BEARER_TOKEN`. In CI, answer both with flags:

```bash
carina init \
  --accept-egress github.com/tokuhirom/carina-provider-sakura \
  --accept-credentials github.com/tokuhirom/carina-provider-sakura
```

`carina-providers.lock` records the exact release and checksum, and
`carina init --upgrade` moves to the newest release that matches
`version`.

Each provider release needs a Carina release that speaks the same provider
protocol and can load the component:

| Provider | Carina |
| -------- | ------ |
| v0.5.0 | v0.23.1 (protocol 30) |
| v0.4.0 and v0.4.1 | v0.21.0 to v0.23.1 (protocol 30) |
| v0.3.0 and earlier | v0.14.0 to v0.19.0 (protocol 28) |

Releases from v0.5.0 on are built with Rust 1.100, whose components
Carina v0.23.0 and earlier cannot load: they fail with `component imports
instance wasi:cli/exit@0.2.12, but a matching implementation was not found
in the linker`. Upgrade Carina first, then the provider.

To upgrade an existing project from Carina v0.18.0, first set `version`
to `'~0.4'` (`'~0.1'` matches v0.1.x only), run
`carina init --upgrade` with Carina v0.21.0, then upgrade Carina to
v0.23.1. Carina v0.22.0 and later refuse the lock file format v0.18.0
wrote, and v0.21.0 is the last release that converts it. After that you can
move to `'~0.5'`. Saved plans must be made again.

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

Run Carina through **`carina-sakura`**. It finds your service principal
key the same way usacloud, Terraform and the SAKURA Cloud SDKs do,
exchanges it for a short-lived access token, and runs `carina` with the
token in `SAKURA_BEARER_TOKEN`. Every argument goes to `carina`
unchanged:

```bash
carina-sakura plan
carina-sakura apply
SAKURA_PROFILE=staging carina-sakura plan
```

The provider reads the token from that variable, so the provider block
needs no credentials. To use another variable, name it:

```crn
provider sakura {
  source       = 'github.com/tokuhirom/carina-provider-sakura'
  version      = '~0.5'
  bearer_token = env('STAGING_SAKURA_TOKEN')
}
```

| Attribute | Meaning |
| --------- | ------- |
| `bearer_token` | A SAKURA Cloud access token. Default: `SAKURA_BEARER_TOKEN`, which `carina-sakura` sets. A secret: only a direct `env('NAME')` is accepted |

`carina-sakura` reads the key from (sacloud-sdk-go decides the details):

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
profiles (`~/.usacloud/<name>/config.json`) are read too. A profile with
only an API key is rejected. See the
[profile specification](https://github.com/sacloud/guide/blob/main/profile/README.md).
Set `CARINA_BIN` to run a `carina` that is not on `PATH`. If
`SAKURA_BEARER_TOKEN` is already set, `carina-sakura` passes it through
unchanged, so CI can provide a token another way.

Install `carina-sakura` from a release
(`carina-sakura-<version>-<os>-<arch>.tar.gz` on
[GitHub releases](https://github.com/tokuhirom/carina-provider-sakura/releases))
or with Go:

```bash
go install github.com/tokuhirom/carina-provider-sakura/cmd/carina-sakura@latest
```

Things to know:

- **The token expires.** `carina-sakura` prints when. A run that outlives
  it (a very long `apply`, or a saved plan applied later) fails with an
  error asking you to run `carina-sakura` again.
- **Working without credentials.** `carina validate` never reads the
  variable. `carina plan` works without it until the first API call, which
  fails with a message. If the block names a variable with `env()`, `plan`
  fails when it is unset.
- **Plans do not contain the token.** `carina plan --json` and saved plan
  files record only the variable name and a hash of the token.
- **A saved plan needs the same token.** `carina apply <plan file>` refuses
  a plan made with another token. Whether two `carina-sakura` runs get the
  same one depends on where the key comes from:

  | Key from | Token |
  | -------- | ----- |
  | A SAKURA Cloud profile | Cached in the profile directory and reused until shortly before it expires |
  | `SAKURA_*` variables only, with no profile | A new token on every run |

  So with a profile, `carina-sakura plan --out plan.json` and
  `carina-sakura apply plan.json` work as separate commands until the token
  expires; after that, plan again. Without a profile, which is common in
  CI, or on another machine, the apply is refused. Run both steps in one
  `carina-sakura` run there, for example through a shell:

  ```bash
  CARINA_BIN=bash carina-sakura -c \
    'carina plan --out plan.json && carina apply plan.json'
  ```

  Or obtain a token yourself and set `SAKURA_BEARER_TOKEN` to it for both
  steps.

## Endpoints

| API | Default endpoint | Override variable |
| --- | ---------------- | ----------------- |
| Security Control | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/securitycontrol/1.0` | `SAKURA_ENDPOINTS_SECURITY_CONTROL` |
| SimpleMQ queues | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_SIMPLE_MQ_QUEUE` |
| KMS | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_KMS` |
| Secret Manager | `https://secure.sakura.ad.jp/cloud/zone/tk1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_SECRETMANAGER` |
| Simple Notification | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_SIMPLE_NOTIFICATION` |
| EventBus | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/cloud/1.1` | `SAKURA_ENDPOINTS_EVENTBUS` |
| IAM | `https://secure.sakura.ad.jp/cloud/api/iam/1.0` | `SAKURA_ENDPOINTS_IAM` |
| Object Storage | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/objectstorage/1.0` (plus `/fed/v1` or `/<site>/v2`) | `SAKURA_ENDPOINTS_OBJECT_STORAGE` |
| API Gateway | `https://secure.sakura.ad.jp/cloud/api/apigw/1.0` | `SAKURA_ENDPOINTS_APIGW` |
| Monitoring Suite | `https://secure.sakura.ad.jp/cloud/zone/is1a/api/monitoring/1.0` | `SAKURA_ENDPOINTS_MONITORING_SUITE` |
| CloudHSM | `https://secure.sakura.ad.jp/cloud/zone/is1b/api/cloud/1.1` | `SAKURA_ENDPOINTS_CLOUDHSM` |
| Networking Suite | `https://secure.sakura.ad.jp/cloud/zone/is1c/api/cloud/1.1` | `SAKURA_ENDPOINTS_NETWORKING_SUITE` |
| Add-on | `https://secure.sakura.ad.jp/cloud/api/addon/1.0` | `SAKURA_ENDPOINTS_ADDON` |

CloudHSM uses `is1b` (Ishikari zone 2), the default zone of
sacloud-sdk-go's CloudHSM client. CloudHSMs in other zones are not
supported yet.

The override variables are honoured only when the provider runs
outside Carina (its tests). Carina passes no environment variables to
third-party providers and limits the component to
`secure.sakura.ad.jp`, so an override has no effect under `carina`
yet.

The provider block's only attributes are the credentials above.
