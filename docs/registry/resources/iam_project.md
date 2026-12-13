# sakura.iam.Project

An IAM project: the unit that owns SAKURA Cloud resources, service
principals and IAM policies.

The Terraform provider calls this resource `sakura_iam_project`.

## Example

```crn
let platform = sakura.iam.Folder {
  name = 'platform'
}

let app = sakura.iam.Project {
  code             = 'example-app'
  name             = 'app'
  description      = 'Production of the app'
  parent_folder_id = platform.folder_id
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `code` | string | yes | | replaces the project |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |
| `parent_folder_id` | string | no | | in place (moves the project) |

- `code`: project code, unique across SAKURA Cloud.
- `parent_folder_id`: ID of the [folder](iam_folder.md) the project is
  in. Omit it for the top level. Changing or removing it moves the
  project with `move-projects`.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `project_id` | string | Resource ID assigned by SAKURA Cloud |
| `status` | string | Project status reported by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Destroy is prevented by default.** Deleting a project deletes its
  service principals and policies with it. To delete a project, first
  add `directives { prevent_destroy = false }` to it and apply, then
  remove it and apply again (see
  [Activation](security_control_activation.md) for why it takes two
  steps). SAKURA Cloud refuses to delete a project that still holds
  resources.
- A project that is already gone counts as deleted.
- If the create request times out, the provider adopts the project with
  the requested `code`, which is unique.

## Import

The identifier is `project_id`:

```crn
import {
  to = sakura.iam.Project 'app'
  id = '100000000002'
}

let app = sakura.iam.Project {
  code = 'example-app'
  name = 'app'
}
```
