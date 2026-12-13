# ADR 0009: Prevent destroying resources whose loss cannot be undone

- Status: Accepted
- Date: 2026-12-13

## Context

Carina lets a provider mark a resource type with
`default_prevent_destroy()`. Carina then refuses to delete or replace a
resource of that type unless the configuration opts out explicitly with
`directives { prevent_destroy = false }`; `carina destroy --force`
overrides it. Carina's provider guide
(`site/src/content/providers/writing/schemas.md` at the pinned revision)
says to use it only where deletion has unusually severe consequences.

terraform-provider-sakura, whose names we follow
([ADR 0007](0007-name-resources-after-terraform.md)), has no default
deletion protection: `terraform destroy` deletes buckets, KMS keys and the
rest like any other resource. Terraform users get protection only by
writing `lifecycle { prevent_destroy = true }` themselves.

## Decision

Mark a resource type with `default_prevent_destroy()` when deleting it
loses data or access that cannot be restored, or turns protection off.
Today that is:

| Resource | What a delete loses |
| -------- | ------------------- |
| `security_control.Activation` | Security Control is turned off for the project. |
| `kms.Key` | Data encrypted with the key can no longer be decrypted. |
| `secret_manager.Vault` | Every secret in the vault. |
| `iam.Project` | The project's service principals and policies. |
| `iam.Policy` | All grants on the target (delete empties the bindings), which can lock people and the service principal Carina runs as out. |
| `iam.OrganizationIdPolicy` | The same, for the organization. |
| `object_storage.Bucket` | The objects in the bucket. |

Everything else is unprotected, as in Terraform: deleting it loses only
configuration that the `.crn` file can recreate.

Each protected resource's page says so under "Lifecycle" and shows the
two-step opt-out (add `prevent_destroy = false`, apply, then remove the
resource). [Adding a resource](../adding-a-resource.md) asks the same
question for every new resource.

## Consequences

- This differs from terraform-provider-sakura. Users moving from
  Terraform need an extra apply before deleting a protected resource, and
  a plan that would replace one fails until they opt out.
- A mistaken removal from a `.crn` file, or a change that forces
  replacement, cannot silently destroy keys, secrets, grants or data.
- Adding protection to an existing type later blocks deletes that
  worked before, and removing it changes what plans allow, so the list
  above changes only by a new ADR or an amendment to this one.
