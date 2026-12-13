# Feedback for SAKURA Cloud: SimpleMQ queues (`/commonserviceitem`)

Part of the [SAKURA Cloud feedback](README.md). Proposals give the
problem, its impact on infrastructure as code and the suggested change;
observations are the dated log (JST) behind them.

## Proposals

No proposals specific to this API yet.

Cross-cutting proposals that also apply here: [Full resource state in create requests](README.md#7-full-resource-state-in-create-requests), [Defined `PUT` semantics for omitted fields](README.md#8-defined-put-semantics-for-omitted-fields), [Filters as real query parameters](README.md#13-filters-as-real-query-parameters), [One type per field, in both directions](README.md#16-one-type-per-field-in-both-directions).

## Observations

- **Create cannot set the queue settings (2026-12-13).**
  `CreateQueueRequest` takes only `Name`, `Description`, `Tags` and
  `Icon`; `VisibilityTimeoutSeconds` and `ExpireSeconds` can only be set
  by a following `PUT` (`ConfigQueueRequest`). IaC needs two requests,
  and has to record a queue whose second request failed. Accepting
  `Settings` on create would make it one atomic step.
- **The defaults are not stated (2026-12-13).** The spec gives `30` and
  `345600` only as `example` values of `VisibilityTimeoutSeconds` and
  `ExpireSeconds`. The provider uses them as defaults because sakumock
  does; a `default` keyword would make that authoritative.
- **The list filter cannot be expressed in OpenAPI (2026-12-13).**
  `listQueues` says to call `/commonserviceitem?{"Filter":{"Provider.Class":"simplemq"}}`,
  a bare JSON query string with no parameter name. Without it the list
  can include other services' common service items, which do not match
  the `CommonServiceItem` schema. Generated clients cannot send it;
  sacloud-sdk-go patches its generated code
  (`api/simplemq/patch/01_list_filter.patch`) and this provider hand-writes
  the request. A named query parameter, or a `/simplemq/queues` path,
  would fix both.
- **`PUT` semantics for omitted fields are not stated (2026-12-13).**
  `ConfigQueueRequest` marks only `Settings` as required. The spec does
  not say whether an omitted `Description` or `Tags` keeps or clears the
  current value. sakumock clears them; the provider always sends
  `Description` (empty to clear) but can only omit an empty `Tags` list
  because the generated type skips empty arrays.
- **`ID` is `oneOf: [string, integer]` (2026-12-13).**
  `CommonServiceItem.ID` may be either type, while the path parameter is a
  string. One type would remove a union from every client.
- **Another error format (2026-12-13).** The `/cloud/1.1` APIs answer with
  `is_fatal`, `serial`, `status`, `error_code` and `error_msg`, unlike the
  RFC 7807 bodies of Security Control. Clients need both decoders.
