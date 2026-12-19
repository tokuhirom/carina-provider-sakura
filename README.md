# carina-provider-sakura

SAKURA Cloud provider for [Carina](https://github.com/carina-rs/carina).

## Status

Pre-release. The provider ships as a `wasm32-wasip2` component built with
the Carina plugin SDK (Carina v0.18.0, protocol 28). See
[`docs/design.md`](docs/design.md) for the design and
[`docs/adr/`](docs/adr/) for recorded decisions.

The provider authenticates with SAKURA Cloud service principal keys
only ([ADR 0002](docs/adr/0002-service-principal-keys-only.md)). Run
Carina through the `carina-sakura` wrapper (Go, sacloud-sdk-go): it reads
your SAKURA profile, exchanges the key for an access token and passes it
to the provider block as `bearer_token = env('SAKURA_BEARER_TOKEN')`
([ADR 0007](docs/adr/0007-credentials-through-provider-block.md),
[Authentication](docs/registry/index.md#authentication)). The provider
is verified against [sakumock](https://github.com/sacloud/sakumock).

> [!WARNING]
> Until Carina protects provider block values, `carina plan --json` and
> saved plans contain the access token in plain text.

## Resources

| Carina resource | What it manages |
| --------------- | --------------- |
| [`sakura.security_control.Activation`](docs/registry/resources/security_control_activation.md) | Turning Security Control on for the project |
| [`sakura.security_control.EvaluationRule`](docs/registry/resources/security_control_evaluation_rule.md) | Which Security Control checks run, and on what |
| [`sakura.security_control.AutomatedAction`](docs/registry/resources/security_control_automated_action.md) | Notifications or workflow runs triggered by findings |
| [`sakura.simple_mq.Queue`](docs/registry/resources/simple_mq_queue.md) | A SimpleMQ message queue and its delivery settings |
| [`sakura.kms.Key`](docs/registry/resources/kms_key.md) | A KMS encryption key and whether it can be used |
| [`sakura.secret_manager.Vault`](docs/registry/resources/secret_manager_vault.md) | A Secret Manager vault, encrypted with a KMS key |
| [`sakura.secret_manager.Secret`](docs/registry/resources/secret_manager_secret.md) | A secret in a Secret Manager vault |
| [`sakura.simple_notification.Destination`](docs/registry/resources/simple_notification_destination.md) | A Simple Notification email address or webhook URL |
| [`sakura.simple_notification.Group`](docs/registry/resources/simple_notification_group.md) | The destinations a Simple Notification is sent to |
| [`sakura.simple_notification.Routing`](docs/registry/resources/simple_notification_routing.md) | Which notifications of a service reach a group |
| [`sakura.eventbus.ProcessConfiguration`](docs/registry/resources/eventbus_process_configuration.md) | What an EventBus schedule or trigger runs |
| [`sakura.eventbus.Schedule`](docs/registry/resources/eventbus_schedule.md) | When an EventBus process runs periodically |
| [`sakura.eventbus.Trigger`](docs/registry/resources/eventbus_trigger.md) | Which events run an EventBus process |
| [`sakura.iam.Folder`](docs/registry/resources/iam_folder.md) | An IAM folder of projects and folders |
| [`sakura.iam.Project`](docs/registry/resources/iam_project.md) | An IAM project and the folder it is in |
| [`sakura.iam.Group`](docs/registry/resources/iam_group.md) | An IAM group of users |
| [`sakura.iam.GroupMembership`](docs/registry/resources/iam_group_membership.md) | The users in an IAM group |
| [`sakura.iam.ServicePrincipal`](docs/registry/resources/iam_service_principal.md) | A non-human identity in a project |
| [`sakura.iam.ServicePrincipalKey`](docs/registry/resources/iam_service_principal_key.md) | A public key a service principal signs in with |
| [`sakura.iam.Policy`](docs/registry/resources/iam_policy.md) | Who holds which IAM roles on a project, folder or the organization |
| [`sakura.iam.OrganizationIdPolicy`](docs/registry/resources/iam_organization_id_policy.md) | Who holds the organization's ID roles |
| [`sakura.object_storage.Bucket`](docs/registry/resources/object_storage_bucket.md) | An Object Storage bucket in a site |
| [`sakura.object_storage.BucketEncryptionConfig`](docs/registry/resources/object_storage_bucket_encryption_config.md) | Encryption of a bucket with a KMS key |
| [`sakura.object_storage.BucketReplicationConfig`](docs/registry/resources/object_storage_bucket_replication_config.md) | Replication of a bucket to another site |
| [`sakura.object_storage.Permission`](docs/registry/resources/object_storage_permission.md) | Which buckets a permission's access keys can use |
| [`sakura.apigw.Subscription`](docs/registry/resources/apigw_subscription.md) | An API Gateway subscription to a plan |
| [`sakura.apigw.Service`](docs/registry/resources/apigw_service.md) | An API Gateway backend and its CORS settings |
| [`sakura.apigw.Route`](docs/registry/resources/apigw_route.md) | Which requests reach an API Gateway service |
| [`sakura.apigw.Group`](docs/registry/resources/apigw_group.md) | API Gateway users that may call a route |
| [`sakura.apigw.User`](docs/registry/resources/apigw_user.md) | An API Gateway client, its credentials and groups |
| [`sakura.apigw.Domain`](docs/registry/resources/apigw_domain.md) | An API Gateway custom domain and its certificate |
| [`sakura.apigw.Cert`](docs/registry/resources/apigw_cert.md) | An uploaded API Gateway TLS certificate |
| [`sakura.apigw.Oidc`](docs/registry/resources/apigw_oidc.md) | An OpenID Connect provider for API Gateway services |
| [`sakura.monitoring_suite.LogStorage`](docs/registry/resources/monitoring_suite_log_storage.md) | A Monitoring Suite log storage and its retention |
| [`sakura.monitoring_suite.MetricStorage`](docs/registry/resources/monitoring_suite_metric_storage.md) | A Monitoring Suite metric storage |
| [`sakura.monitoring_suite.TraceStorage`](docs/registry/resources/monitoring_suite_trace_storage.md) | A Monitoring Suite trace storage and its retention |
| [`sakura.monitoring_suite.LogRouting`](docs/registry/resources/monitoring_suite_log_routing.md) | Which service's logs go to a Monitoring Suite log storage |
| [`sakura.monitoring_suite.MetricRouting`](docs/registry/resources/monitoring_suite_metric_routing.md) | Which service's metrics go to a Monitoring Suite metric storage |
| [`sakura.monitoring_suite.AlertProject`](docs/registry/resources/monitoring_suite_alert_project.md) | A Monitoring Suite alert project |
| [`sakura.monitoring_suite.AlertRule`](docs/registry/resources/monitoring_suite_alert_rule.md) | A PromQL alert rule with warning and critical thresholds |
| [`sakura.monitoring_suite.AlertLogMeasureRule`](docs/registry/resources/monitoring_suite_alert_log_measure_rule.md) | Counts matching logs into a metric storage for alerting |
| [`sakura.monitoring_suite.AlertNotificationTarget`](docs/registry/resources/monitoring_suite_alert_notification_target.md) | Where Monitoring Suite alerts are sent |
| [`sakura.monitoring_suite.AlertNotificationRouting`](docs/registry/resources/monitoring_suite_alert_notification_routing.md) | Which alerts go to a notification target |
| [`sakura.monitoring_suite.Dashboard`](docs/registry/resources/monitoring_suite_dashboard.md) | A Monitoring Suite dashboard |
| [`sakura.cloudhsm.CloudHSM`](docs/registry/resources/cloudhsm_cloudhsm.md) | A CloudHSM partition and its network |
| [`sakura.cloudhsm.Client`](docs/registry/resources/cloudhsm_client.md) | A certificate allowed to use a CloudHSM |
| [`sakura.cloudhsm.Peer`](docs/registry/resources/cloudhsm_peer.md) | Pairs a CloudHSM with your local router |
| [`sakura.cloudhsm.License`](docs/registry/resources/cloudhsm_license.md) | A license for the CloudHSM client software |
| [`sakura.networking_suite.SubnetGroup`](docs/registry/resources/networking_suite_subnet_group.md) | A Networking Suite subnet group (a region's IPv4 range) |
| [`sakura.networking_suite.Subnet`](docs/registry/resources/networking_suite_subnet.md) | A Networking Suite subnet in a zone |
| [`sakura.networking_suite.Address`](docs/registry/resources/networking_suite_address.md) | An address reserved in a Networking Suite subnet |
| [`sakura.addon.Ai`](docs/registry/resources/addon_ai.md) | An Add-on AI service (Azure AI Services) |
| [`sakura.addon.Datalake`](docs/registry/resources/addon_datalake.md) | An Add-on data lake (Azure Data Lake Storage) |
| [`sakura.addon.Dwh`](docs/registry/resources/addon_dwh.md) | An Add-on data warehouse |
| [`sakura.addon.Etl`](docs/registry/resources/addon_etl.md) | An Add-on data ETL service |
| [`sakura.addon.Query`](docs/registry/resources/addon_query.md) | An Add-on query service |
| [`sakura.addon.Search`](docs/registry/resources/addon_search.md) | An Add-on search service (Azure AI Search) |
| [`sakura.addon.Streaming`](docs/registry/resources/addon_streaming.md) | An Add-on streaming service (Azure Stream Analytics) |
| [`sakura.addon.Cdn`](docs/registry/resources/addon_cdn.md) | An Add-on CDN (Azure Front Door) |
| [`sakura.addon.Ddos`](docs/registry/resources/addon_ddos.md) | An Add-on DDoS protection (Azure Front Door) |
| [`sakura.addon.Waf`](docs/registry/resources/addon_waf.md) | An Add-on WAF (Azure Front Door) |

Start with the [provider overview](docs/registry/index.md) (installing,
authentication, endpoints) and the
examples for [Security Control](examples/security-control/main.crn),
[SimpleMQ](examples/simple-mq/main.crn),
[KMS and Secret Manager](examples/secret-manager/main.crn),
[Simple Notification](examples/simple-notification/main.crn),
[EventBus](examples/eventbus/main.crn),
[IAM](examples/iam/main.crn),
[Object Storage](examples/object-storage/main.crn),
[API Gateway](examples/apigw/main.crn),
[Monitoring Suite](examples/monitoring-suite/main.crn),
[CloudHSM](examples/cloudhsm/main.crn) and
[Add-on](examples/addon/main.crn).
Contributors adding resources should read
[docs/adding-a-resource.md](docs/adding-a-resource.md).

## Development

Tools and tasks are defined in `mise.toml` and pinned in `mise.lock`.
Install [mise](https://mise.jdx.dev/), then:

```sh
mise install          # Rust toolchain (with wasm32-wasip2) and sakumock
mise run test         # unit tests + sakumock-backed tests
mise run lint         # cargo fmt --check + clippy
mise run wasm         # build the WASM component
mise run ci           # everything CI runs
mise tasks            # list all tasks
```

`rust-toolchain.toml` pins the same Rust version for plain `rustup` users,
and `.github/wasm-toolchain` pins it for release builds; keep all three in
sync (`mise run release-check` fails otherwise).

### Testing against sakumock

Tests under `carina-provider-sakura/tests/` start the sakumock service
of the API they test (`sakumock security-control`, `sakumock simplemq`)
on a free loopback port. They use
`SAKUMOCK_BIN`, or `sakumock` on `PATH` (mise provides it), and are skipped
when neither is available. `mise run test` sets `SAKUMOCK_REQUIRED=1`, which
makes a missing binary a failure.

### Releasing

Releases are versioned by [tagpr](https://github.com/Songmu/tagpr)
([ADR 0005](docs/adr/0005-version-and-tag-with-tagpr.md)) and built by
`.github/workflows/release.yml` on top of
[carina-rs/provider-release](https://github.com/carina-rs/provider-release)
([ADR 0004](docs/adr/0004-release-with-provider-release.md)).

tagpr keeps a release pull request open that bumps the version in
`Cargo.toml`/`Cargo.lock` and updates `CHANGELOG.md`. Label it
`tagpr:minor` or `tagpr:major` for a bigger bump (default: patch). Merging
it tags the merge commit and starts `release.yml` on that tag, which
checks that the tag matches the crate version, builds and optimizes the
component and the `carina-sakura` wrapper, attaches
`carina-provider-sakura-v<version>.wasm`, the docs bundle and the wrapper
archives to a draft GitHub release, publishes it, then installs that
release with the Carina CLI and runs `scripts/smoke-carina.sh` against it.

Releases are immutable ([ADR 0013](docs/adr/0013-immutable-releases.md)):
a tag's assets are never replaced; fix a bad release with a new version.
To retry a failed run, run `release.yml` again from the Actions tab on the
tag while its release is still a draft.

`mise run release-check` runs the pre-release checks locally, and
`mise run smoke file <path.wasm>` (or `github <version>`) runs the smoke
test with a `carina` binary on `PATH`.

### Updating tools

Change the version in `mise.toml`, then run `mise run lock` and commit
`mise.lock`. CI fails when `mise.lock` is stale.

### API specifications

`openapi/` holds the SAKURA Cloud portal OpenAPI specifications the API
clients are written against
(<https://manual.sakura.ad.jp/api/cloud/portal/>). They are copied as
published; refresh them from the portal rather than editing them.
