# sakura.secret_manager.Vault

A vault in [Secret Manager](https://manual.sakura.ad.jp/cloud/appliance/secretsmanager/index.html).
It holds secrets encrypted with a [KMS key](kms_key.md).

The Terraform provider calls this resource `sakura_secret_manager`.

## Example

```crn
let app_key = sakura.kms.Key {
  name = 'app-key'
}

let app_secrets = sakura.secret_manager.Vault {
  name        = 'app-secrets'
  description = 'Secrets of the application'
  kms_key_id  = app_key.key_id
  tags        = ['app']
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `kms_key_id` | string | yes | | replaces |
| `description` | string | no | | in place |
| `tags` | list of string | no | | in place |

- `name`: 1 to 255 characters. Names do not have to be unique.
- `kms_key_id`: the KMS key that encrypts the vault's secrets. SAKURA
  Cloud cannot change it, so a new key replaces the vault, and **the
  replacement loses the secrets in the old vault**.

Removing `description` or `tags` from the configuration clears them.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `vault_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time |

## Lifecycle

- **Destroy is prevented by default.** Deleting a vault deletes every
  secret in it. To delete a vault, first add
  `directives { prevent_destroy = false }` to it and apply, then remove
  it and apply again.
- **Delete** removes the vault. A vault that is already gone counts as
  deleted.
- If the create request times out, the provider adopts the new vault
  only when exactly one vault has the requested name, KMS key,
  description and tags. Otherwise it reports that nothing was created
  and names the vault to check for.
- Manage the secrets in a vault with
  [`sakura.secret_manager.Secret`](secret_manager_secret.md).

## Import

The identifier is `vault_id`:

```crn
import {
  to = sakura.secret_manager.Vault 'app_secrets'
  id = '110000000020'
}

let app_secrets = sakura.secret_manager.Vault {
  name       = 'app-secrets'
  kms_key_id = '110000000010'
}
```
