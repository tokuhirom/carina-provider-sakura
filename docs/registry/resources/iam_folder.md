# sakura.iam.Folder

An IAM folder. Folders group [projects](iam_project.md) and other
folders into a tree, so that IAM policies can be granted on a whole
branch.

The Terraform provider calls this resource `sakura_iam_folder`.

## Example

```crn
let platform = sakura.iam.Folder {
  name        = 'platform'
  description = 'Projects of the platform team'
}

let staging = sakura.iam.Folder {
  name      = 'staging'
  parent_id = platform.folder_id
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `description` | string | no | | in place |
| `parent_id` | string | no | | in place (moves the folder) |

- `parent_id`: ID of the parent folder. Omit it to put the folder at the
  top level. Changing or removing it moves the folder with
  `move-folders`.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `folder_id` | string | Resource ID assigned by SAKURA Cloud |
| `created_at` | string | Creation time (RFC 3339) |

## Lifecycle

- **Delete** removes the folder. SAKURA Cloud refuses to delete a folder
  that still holds projects or folders. A folder that is already gone
  counts as deleted.
- If the create request times out, the provider adopts the new folder
  only when exactly one folder has the requested name, parent and
  description.

## Import

The identifier is `folder_id`:

```crn
import {
  to = sakura.iam.Folder 'platform'
  id = '100000000001'
}

let platform = sakura.iam.Folder {
  name = 'platform'
}
```
