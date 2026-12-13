# sakura.security_control.AutomatedAction

Runs an action when Security Control reports a finding that matches a
condition. The action is either a simple notification or a workflow run.

## Example

```crn
let notify = sakura.security_control.AutomatedAction {
  name                = 'notify-security-team'
  description         = 'Notify the security team about every finding'
  execution_condition = 'true'

  simple_notification = {
    service_principal_id  = '113700000000'
    notification_group_id = '113700000001'
  }
}

let remediate = sakura.security_control.AutomatedAction {
  name                = 'remediate'
  execution_condition = 'true'
  is_enabled          = false

  workflow = {
    service_principal_id = '113700000000'
    workflow_id          = '113700000002'
    args                 = '{"server_id": 113700000003}'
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
  finding. The action runs only when it evaluates to true.
- Set exactly one of `simple_notification` and `workflow`. Switching
  from one to the other is an in-place update.

### `simple_notification`

| Name | Type | Required | Description |
| ---- | ---- | -------- | ----------- |
| `service_principal_id` | string | yes | Service principal with the create/delete role, used to send the notification |
| `notification_group_id` | string | yes | Simple notification group to notify |

### `workflow`

| Name | Type | Required | Description |
| ---- | ---- | -------- | ----------- |
| `service_principal_id` | string | yes | Service principal with the workflow role, used to run the workflow |
| `workflow_id` | string | yes | Workflow to run |
| `args` | string | no | Arguments for the workflow, as a JSON string. Required when the workflow takes arguments |
| `name` | string | no | Name of the execution |
| `revision_id` | int | no | Revision to run. Defaults to the latest revision |
| `revision_alias` | string | no | Alias of the revision to run. Defaults to the latest revision |

The service principals must already have the roles above. Otherwise
the action is created, but fails when it runs.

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
