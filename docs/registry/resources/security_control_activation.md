# sakura.security_control.Activation

Turns Security Control on for the current project. A project has at most
one activation.

## Example

```crn
let activation = sakura.security_control.Activation {
  service_principal_id = '113700000000'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `service_principal_id` | string | yes | | in place |
| `is_active` | bool | no | `true` | in place |

- `service_principal_id`: ID of the service principal Security Control
  uses to read the resources it evaluates.
- `is_active`: whether Security Control is on.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `automated_action_limit` | int | How many automated actions the project can register |

## Lifecycle

- **Create** activates the project. If the project is already
  activated, create fails; adopt the existing activation with an
  `import` block instead.
- **Delete** turns Security Control off (`is_active = false`). SAKURA
  Cloud cannot remove an activation.
- Destruction is **prevented by default**. To allow it, set
  `prevent_destroy = false` in the resource's `directives`.

## Import

The identifier is always `activation`.
