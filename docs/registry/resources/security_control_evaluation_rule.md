# sakura.security_control.EvaluationRule

Configures one Security Control evaluation rule: whether it runs and
which resources it looks at.

SAKURA Cloud defines the rules; they cannot be created or removed. This
resource manages the configuration of one existing rule. Declare one
resource per rule you want to control.

## Example

```crn
let no_public_servers = sakura.security_control.EvaluationRule {
  evaluation_rule_id   = 'server-no-public-ip'
  service_principal_id = '113700000000'
  zones                = ['is1a', 'tk1a']
}

let threat_detections = sakura.security_control.EvaluationRule {
  evaluation_rule_id = 'addon-threat-detections'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `evaluation_rule_id` | string (enum) | yes | | replaces |
| `is_enabled` | bool | no | `true` | in place |
| `service_principal_id` | string | no | | in place |
| `zones` | list(string) | no | every zone | in place |
| `sites` | list(string) | no | every site | in place |

- `evaluation_rule_id`: the rule. See [Rules](#rules).
- `is_enabled`: whether the rule is evaluated.
- `service_principal_id`: the service principal used to read the
  evaluated resources. Not accepted by rules without parameters.
- `zones`: zones to evaluate. Only for zoned rules. Omit it to evaluate
  every zone.
- `sites`: object storage sites to evaluate. Only for
  `objectstorage-bucket-encryption-enabled`. Omit it to evaluate every
  site.

Setting `zones` or `sites` on a rule that does not take them is an
error.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `description` | string | Description of the rule, from SAKURA Cloud |
| `iam_roles_required` | list(string) | IAM roles the service principal needs for this rule |

## Rules

| `evaluation_rule_id` | Parameters |
| -------------------- | ---------- |
| `server-no-public-ip` | `service_principal_id`, `zones` |
| `disk-encryption-enabled` | `service_principal_id`, `zones` |
| `dba-encryption-enabled` | `service_principal_id`, `zones` |
| `dba-no-public-ip` | `service_principal_id`, `zones` |
| `addon-threat-detection-enabled` | `service_principal_id`, `zones` |
| `nosql-encryption-enabled` | `service_principal_id`, `zones` |
| `objectstorage-bucket-encryption-enabled` | `service_principal_id`, `sites` |
| `objectstorage-bucket-acl-changed` | `service_principal_id` |
| `addon-datalake-no-public-access` | `service_principal_id` |
| `addon-dwh-no-public-access` | `service_principal_id` |
| `elb-logging-enabled` | `service_principal_id` |
| `iam-member-operation-detected` | `service_principal_id` |
| `addon-threat-detections` | none |
| `addon-vulnerability-detections` | none |

## Lifecycle

- **Create** writes the configuration to the rule. Whatever was set on
  the rule before is overwritten.
- **Update** writes the whole configuration again. Removing `zones` or
  `sites` means "every zone" or "every site".
- **Delete** disables the rule (`is_enabled = false`) and leaves its
  parameters as they are.

## Import

The identifier is the rule ID, for example `server-no-public-ip`.
