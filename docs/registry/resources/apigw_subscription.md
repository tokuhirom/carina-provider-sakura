# sakura.apigw.Subscription

An API Gateway subscription: the paid plan that
[services](apigw_service.md) run under. Creating one starts billing for
the plan; deleting it cancels the subscription.

## Example

```crn
let main = sakura.apigw.Subscription {
  name    = 'main'
  plan_id = '00000000-0000-4000-8000-000000000001'
}
```

## Arguments

| Name | Type | Required | Default | Change |
| ---- | ---- | -------- | ------- | ------ |
| `name` | string | yes | | in place |
| `plan_id` | string | yes | | replaces the subscription |

- `name`: must be unique among your subscriptions. The API does not
  return the new subscription's ID, so the provider finds it by name and
  refuses to create a second one with the same name.
- `plan_id`: the plan's ID, from the control panel or `GET /plans`.

## Attributes

| Name | Type | Description |
| ---- | ---- | ----------- |
| `subscription_id` | string | Subscription ID assigned by SAKURA Cloud |
| `resource_id` | string | Resource ID assigned by SAKURA Cloud |
| `monthly_request` | int | Requests made this month |

## Lifecycle

- **Create** subscribes to the plan, then finds the subscription by name.
- **Update** renames the subscription. Changing the plan replaces it.
- **Delete** cancels the subscription; one that is already gone counts
  as deleted.

## Import

The identifier is the subscription ID:

```crn
import {
  to = sakura.apigw.Subscription 'main'
  id = '3f1e2d3c-4b5a-6978-8a9b-0c1d2e3f4a5b'
}

let main = sakura.apigw.Subscription {
  name    = 'main'
  plan_id = '00000000-0000-4000-8000-000000000001'
}
```
