# sakura.cloudhsm.License

A CloudHSM software license: the license for the HSM client software.
It is not tied to a [CloudHSM](cloudhsm_cloudhsm.md).

## Example

```crn
let license = sakura.cloudhsm.License {
  name = 'app-hsm-client'
  tags = ['prod']
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |
| `tags` | list(string) | no | | in place |
| `service_class` | string | no | `cloud/cloudhsm/license/l7` | replace |

`service_class` is the license type; Type-L7
(`cloud/cloudhsm/license/l7`) is the only one.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `license_id` | string | License ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time |

## Lifecycle

- **Update** changes the name, description and tags in place.
- **Delete** removes the license; one that is already gone counts as
  deleted.
- If the create request times out, the provider does not adopt a
  license (names need not be unique): check for a new one before
  applying again.

## Import

The identifier is the license ID:

```crn
import {
  to = sakura.cloudhsm.License 'license'
  id = '113700000400'
}

let license = sakura.cloudhsm.License {
  name = 'app-hsm-client'
}
```
