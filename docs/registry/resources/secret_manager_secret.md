# sakura.secret_manager.Secret

A secret in a [Secret Manager](https://manual.sakura.ad.jp/cloud/appliance/secretsmanager/index.html)
[vault](secret_manager_vault.md). SAKURA Cloud keeps every value written
to a secret as a numbered version.

The Terraform provider calls this resource `sakura_secret_manager_secret`.

## Example

```crn
let app_key = sakura.kms.Key {
  name = 'app-key'
}

let app_secrets = sakura.secret_manager.Vault {
  name       = 'app-secrets'
  kms_key_id = app_key.key_id
}

let db_password = sakura.secret_manager.Secret {
  vault_id = app_secrets.vault_id
  name     = 'db-password'
  value    = secret(env('DB_PASSWORD'))
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `vault_id` | string | yes | | replaces |
| `name` | string | yes | | replaces |
| `value` | string | yes | | in place (new version) |

- `name`: 1 to 255 characters, unique in the vault.
- `value`: write-only. The provider never reads it back. Wrap it in
  `secret(...)` so that Carina keeps only a hash of it in its state and
  hides it in plans; a plain string is stored in the state as written.
  Changing the value stores a new version. Earlier versions stay in
  SAKURA Cloud until the secret is deleted.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `latest_version` | int | Version number of the current value |

## Lifecycle

- **Create** refuses a name that already exists in the vault, because
  SAKURA Cloud would silently add a version to the existing secret.
  Import that secret instead.
- **Delete** removes the secret with every version. A secret that is
  already gone counts as deleted.
- If the create request times out, the provider adopts the secret when
  the vault reports it.
- Deleting the vault deletes its secrets too.

## Import

The identifier is `<vault_id>/<name>`. SAKURA Cloud cannot tell the
provider whether the stored value matches `value`, so the first apply
after an import may store `value` as a new version:

```crn
import {
  to = sakura.secret_manager.Secret 'db_password'
  id = '110000000020/db-password'
}

let db_password = sakura.secret_manager.Secret {
  vault_id = '110000000020'
  name     = 'db-password'
  value    = secret(env('DB_PASSWORD'))
}
```
