# sakura.security_control.EvaluationRule

Configures one Security Control evaluation rule: whether it runs and
which resources it looks at.

SAKURA Cloud defines the rules; they cannot be created or removed. This
resource manages the configuration of one existing rule. Declare one
resource per rule you want to control.

## Example

```crn
let no_public_servers = sakura.security_control.EvaluationRule {
  evaluation_rule_id   = server_no_public_ip
  service_principal_id = '113700000000'
  zones                = ['is1a', 'tk1a']
}

let threat_detections = sakura.security_control.EvaluationRule {
  evaluation_rule_id = addon_threat_detections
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

- `evaluation_rule_id`: the rule, written as a bare enum identifier
  with underscores (`server_no_public_ip`), not as a quoted string. See
  [Rules](#rules).
- `is_enabled`: whether the rule is evaluated.
- `service_principal_id`: the service principal used to read the
  evaluated resources. Not accepted by rules without parameters.
- `zones`: zones to evaluate. Only for zoned rules. Omit it to evaluate
  every zone.
- `sites`: object storage sites to evaluate. Only for
  `objectstorage_bucket_encryption_enabled`. Omit it to evaluate every
  site.

Setting `zones` or `sites` on a rule that does not take them is an
error.

Declare at most one resource per rule. Two resources with the same
`evaluation_rule_id` overwrite each other's configuration on every
apply.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `description` | string | Description of the rule, from SAKURA Cloud |
| `iam_roles_required` | list(string) | IAM roles the service principal needs for this rule |

## Rules

SAKURA Cloud names the rules in kebab-case. In `.crn`, write the same
name with underscores; Carina sends the kebab-case ID to SAKURA Cloud,
and `carina plan` shows it.

| `evaluation_rule_id` | SAKURA Cloud rule ID | Parameters |
| -------------------- | -------------------- | ---------- |
| `server_no_public_ip` | `server-no-public-ip` | `service_principal_id`, `zones` |
| `disk_encryption_enabled` | `disk-encryption-enabled` | `service_principal_id`, `zones` |
| `dba_encryption_enabled` | `dba-encryption-enabled` | `service_principal_id`, `zones` |
| `dba_no_public_ip` | `dba-no-public-ip` | `service_principal_id`, `zones` |
| `addon_threat_detection_enabled` | `addon-threat-detection-enabled` | `service_principal_id`, `zones` |
| `nosql_encryption_enabled` | `nosql-encryption-enabled` | `service_principal_id`, `zones` |
| `objectstorage_bucket_encryption_enabled` | `objectstorage-bucket-encryption-enabled` | `service_principal_id`, `sites` |
| `objectstorage_bucket_acl_changed` | `objectstorage-bucket-acl-changed` | `service_principal_id` |
| `addon_datalake_no_public_access` | `addon-datalake-no-public-access` | `service_principal_id` |
| `addon_dwh_no_public_access` | `addon-dwh-no-public-access` | `service_principal_id` |
| `elb_logging_enabled` | `elb-logging-enabled` | `service_principal_id` |
| `iam_member_operation_detected` | `iam-member-operation-detected` | `service_principal_id` |
| `addon_threat_detections` | `addon-threat-detections` | none |
| `addon_vulnerability_detections` | `addon-vulnerability-detections` | none |

## Lifecycle

- **Create** writes the configuration to the rule. Whatever was set on
  the rule before is overwritten.
- **Update** writes the whole configuration again. Removing `zones` or
  `sites` means "every zone" or "every site".
- **Delete** disables the rule (`is_enabled = false`) and leaves its
  parameters as they are.

## Import

The identifier is the SAKURA Cloud rule ID, for example
`server-no-public-ip`:

```crn
import {
  to = sakura.security_control.EvaluationRule 'no_public_servers'
  id = 'server-no-public-ip'
}

let no_public_servers = sakura.security_control.EvaluationRule {
  evaluation_rule_id = server_no_public_ip
}
```

Importing is optional: create already adopts the rule and overwrites
its configuration.
