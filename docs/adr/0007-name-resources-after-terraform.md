# ADR 0007: Name resources after terraform-provider-sakura

- Status: Accepted
- Date: 2026-12-13

## Context

Resource types are written `sakura.<service>.<Noun>`. Until now the
service part followed the module name we happened to choose, which made
`sakura.simplemq.Queue` and `sakura.secretmanager.Vault`, while:

- [terraform-provider-sakura](https://github.com/sacloud/terraform-provider-sakura)
  (the official Terraform provider, read at `36d5ddc`, 2026-12-11) names
  them `sakura_simple_mq` and `sakura_secret_manager`;
- [sacloud/guide](https://github.com/sacloud/guide/blob/main/profile/README.md)
  uses endpoint keys `simple_mq_queue` and `secretmanager`.

The two SAKURA Cloud sources disagree with each other, so "follow the
conventions" (docs/sacloud-conventions.md) does not settle names alone.
Users moving from Terraform, or running both tools, look for the names
they know, and the maintainer prefers matching Terraform (2026-12-13).

Terraform names are flat (`sakura_<service>_<noun>`), and the noun is
omitted when a service has one main resource (`sakura_kms`,
`sakura_simple_mq`, `sakura_secret_manager`). Carina names need a
service and a noun.

## Decision

1. **Service part: Terraform's service name.** Use the service segment
   of the Terraform resource name, which is also the directory under
   `internal/service/` in terraform-provider-sakura: `security_control`,
   `simple_mq`, `kms`, `secret_manager`, `simple_notification`,
   `eventbus`, `object_storage`, `iam`, `apprun_shared`,
   `apprun_dedicated`, `apigw`, `workflows`, `monitoring_suite`,
   `networking_suite`, `seg`, `addon`, `cloudhsm`, ...
2. **Noun: Terraform's noun in PascalCase.** `sakura_iam_service_principal`
   becomes `sakura.iam.ServicePrincipal`,
   `sakura_secret_manager_secret` becomes `sakura.secret_manager.Secret`.
3. **When Terraform omits the noun**, name the object the API manages:
   `sakura_simple_mq` → `sakura.simple_mq.Queue`, `sakura_kms` →
   `sakura.kms.Key`, `sakura_secret_manager` →
   `sakura.secret_manager.Vault`. Record each such choice on the
   resource page.
4. **Resources Terraform does not have** follow the guide's endpoint key
   for the service and the API's noun.
5. **Unchanged:** endpoint override variables and generated client
   modules keep the guide's endpoint keys (`SAKURA_ENDPOINTS_SECRETMANAGER`,
   `simple_mq_queue`), because they are about the API, not the resource.
   Attribute names keep following the API's vocabulary
   (docs/adding-a-resource.md); where Terraform renames a field (for
   example `enabled` for Security Control's `isActive`), we keep the API
   name.

Current and planned names:

| Terraform | Carina |
| --------- | ------ |
| `sakura_security_control_activation` | `sakura.security_control.Activation` |
| `sakura_security_control_evaluation_rule` | `sakura.security_control.EvaluationRule` |
| `sakura_security_control_automated_action` | `sakura.security_control.AutomatedAction` |
| `sakura_simple_mq` | `sakura.simple_mq.Queue` (was `simplemq.Queue` in v0.1.1) |
| `sakura_kms` | `sakura.kms.Key` |
| `sakura_secret_manager` | `sakura.secret_manager.Vault` |
| `sakura_secret_manager_secret` | `sakura.secret_manager.Secret` (planned) |
| `sakura_simple_notification_group` / `_destination` / `_routing` | `sakura.simple_notification.Group` / `Destination` / `Routing` (planned) |
| `sakura_eventbus_process_configuration` / `_schedule` / `_trigger` | `sakura.eventbus.ProcessConfiguration` / `Schedule` / `Trigger` (planned) |

## Consequences

- `sakura.simplemq.Queue`, released in v0.1.1, is renamed to
  `sakura.simple_mq.Queue`. The provider is pre-release and cannot
  authenticate from Carina yet, so no state exists to migrate; the
  release notes say so.
- Resource page slugs follow the Carina name
  (`docs/registry/resources/simple_mq_queue.md`).
- A Terraform user can find a resource by replacing `sakura_` with
  `sakura.` and splitting off the noun.
