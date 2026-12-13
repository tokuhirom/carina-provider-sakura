# sakura.security_control.AutomatedAction

Runs an action when Security Control reports a finding that matches a
condition. The action is either a simple notification or a workflow run.

## Example

```crn
let notify = sakura.security_control.AutomatedAction {
  name                = 'notify-security-team'
  description         = 'Notify the security team about failed checks'
  execution_condition = 'event.evaluationResult.status == "REJECTED"'

  simple_notification = {
    service_principal_id  = '113700000000'
    notification_group_id = '113700000001'
  }
}

let remediate = sakura.security_control.AutomatedAction {
  name                = 'remediate'
  execution_condition = 'event.evaluationResult.status == "REJECTED" && event.evaluationResult.severity in ["HIGH", "CRITICAL"]'
  is_enabled          = false

  workflow = {
    service_principal_id = '113700000000'
    workflow_id          = '113700000002'
    args                 = {
      server_id = 113700000003
      dry_run   = true
      tags      = ['web', 'db']
      options   = {
        reason = 'security-control'
      }
    }
  }
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |
| `execution_condition` | string | yes | | in place |
| `is_enabled` | bool | no | `true` | in place |
| `simple_notification` | block | one of | | in place |
| `workflow` | block | one of | | in place |

- `execution_condition`: a [CEL](https://cel.dev/) expression over a
  finding. The action runs only when it evaluates to true. See
  [Execution conditions](#execution-conditions).
- Set exactly one of `simple_notification` and `workflow`. Switching
  from one to the other is an in-place update.

### `simple_notification`

| Name | Type | Required | Description |
| ---- | ---- | -------- | ----------- |
| `service_principal_id` | string | yes | Service principal with the create/delete role, used to send the notification |
| `notification_group_id` | string | yes | [Simple notification group](simple_notification_group.md) to notify, for example `ops.group_id` |

### `workflow`

| Name | Type | Required | Description |
| ---- | ---- | -------- | ----------- |
| `service_principal_id` | string | yes | Service principal with the workflow role, used to run the workflow |
| `workflow_id` | string | yes | Workflow to run |
| `args` | map | no | Arguments for the workflow. Required when the workflow takes arguments. See below |
| `name` | string | no | Name of the execution |
| `revision_id` | int | no | Revision to run. Defaults to the latest revision |
| `revision_alias` | string | no | Alias of the revision to run. Defaults to the latest revision |

The service principals must already have the roles above. Otherwise
the action is created, but fails when it runs.

`args` is written as a map and sent to SAKURA Cloud as a JSON object,
so there is no JSON to quote by hand. Values can be strings, numbers,
booleans, lists and nested maps; `null` cannot be written. A JSON
object that differs only in spacing or key order is not reported as a
change. The `remediate` example above shows the syntax.

## Execution conditions

`execution_condition` is a [CEL](https://cel.dev/) expression. The
finding is available as `event.evaluationResult`, with these fields
([SAKURA Cloud manual](https://manual.sakura.ad.jp/cloud/controlpanel/eventlog/security-control.html)):

| Field | Values |
| ----- | ------ |
| `event.evaluationResult.status` | `"REJECTED"` (the check failed), `"FAILED"` (the evaluation itself failed) |
| `event.evaluationResult.severity` | Severity, such as `"HIGH"` or `"CRITICAL"` |
| `event.evaluationResult.evaluation_rule_id` | SAKURA Cloud rule ID, such as `"server-no-public-ip"` |

| Run the action when | `execution_condition` |
| ------------------- | --------------------- |
| Every finding | `'true'` |
| A check fails | `'event.evaluationResult.status == "REJECTED"'` |
| A check fails with high severity or worse | `'event.evaluationResult.status == "REJECTED" && event.evaluationResult.severity in ["HIGH", "CRITICAL"]'` |
| An evaluation fails | `'event.evaluationResult.status == "FAILED"'` |
| One rule reports | `'event.evaluationResult.evaluation_rule_id == "server-no-public-ip"'` |

Write the expression in single quotes, so CEL's double-quoted strings
need no escaping. Rule IDs inside the expression use SAKURA Cloud's
kebab-case form, not the underscore form of
[EvaluationRule](security_control_evaluation_rule.md). Carina does not
check the expression.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `automated_action_id` | string | ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Create** registers the action. A project can register up to
  `automated_action_limit` actions (see
  [Activation](security_control_activation.md)).
- If the create request times out, the provider looks for an action
  with exactly the requested settings and adopts it. If it cannot find
  exactly one, it reports that nothing was created and names the action
  to check for, because SAKURA Cloud gives no way to make the request
  idempotent.
- **Delete** removes the action. An action that is already gone counts
  as deleted.

## Import

The identifier is `automated_action_id`:

```crn
import {
  to = sakura.security_control.AutomatedAction 'notify'
  id = '113700000010'
}

let notify = sakura.security_control.AutomatedAction {
  name                = 'notify-security-team'
  execution_condition = 'true'

  simple_notification = {
    service_principal_id  = '113700000000'
    notification_group_id = '113700000001'
  }
}
```
