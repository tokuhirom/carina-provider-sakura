# Feedback for SAKURA Cloud: EventBus (`/commonserviceitem`)

Part of the [SAKURA Cloud feedback](README.md). Proposals give the
problem, its impact on infrastructure as code and the suggested change;
observations are the dated log (JST) behind them.

## Proposals

Cross-cutting proposals that also apply here: [Defined `PUT` semantics for omitted fields](README.md#8-defined-put-semantics-for-omitted-fields), [Filters as real query parameters](README.md#13-filters-as-real-query-parameters), [Structured fields instead of JSON in strings](README.md#15-structured-fields-instead-of-json-in-strings), [One type per field, in both directions](README.md#16-one-type-per-field-in-both-directions).

### 5. Service principal credentials for EventBus

**Problem.** `set-secret` (`SetSecretRequest`) accepts an API key pair
(`SacloudAPISecret`) or a SimpleMQ API key only.

**Impact on IaC.** Organisations that use service principal keys
exclusively, as this provider does, cannot configure EventBus processes
that call SAKURA Cloud.

**Proposal.** Accept a service principal (ID and public key ID, with the
platform holding the private key, or a reference to an IAM service
principal the process acts as), so no long-lived secret has to be
copied into EventBus.

### 6. Readable, clearable write-only credentials

**Problem.** An EventBus process configuration's secret can be set but
not cleared, and the API does not say whether one is set.

**Impact on IaC.** A tool cannot converge to "no credentials", and
cannot detect that credentials were removed or never set.

**Proposal.** Add `DELETE .../set-secret` (or accept an empty body), and
report `HasSecret: true|false` (never the value) on read.

## Observations

- **`StartsAt` changes type between request and response
  (2026-12-13).** `ScheduleSettings.StartsAt` in
  `openapi/eventbus-api.yaml` is `oneOf: [integer, string]`, and the
  description says requests must send an integer while responses return
  a string. One type (an integer, or an RFC 3339 string) in both
  directions would avoid per-client conversions.
- **`Parameters` is JSON inside a string (2026-12-13).**
  `ProcessConfigurationSettings.Parameters` holds a JSON document as a
  string, and its keys per destination (`group_id`/`message`,
  `queue_name`/`content`, `action`/`resource_id`) appear only in the
  description and the Terraform docs. A per-destination object schema
  would document and validate them.
- **`set-secret` takes API keys only (2026-12-13).** `SetSecretRequest`
  accepts `SacloudAPISecret` (access token and secret) or a SimpleMQ API
  key. Organisations that use service principal keys everywhere have no
  way to give EventBus one.
- **Credentials cannot be unset or read (2026-12-13).** There is no
  call to clear a process configuration's secret, or to tell whether one
  is set, so a declarative tool cannot converge "no credentials".
- **`PUT` with empty `Tags` (2026-12-13).** The update request marks
  `Tags` optional, and generated clients omit an empty list, so whether
  omitting `Tags` keeps or clears them matters. The spec does not say;
  the provider always sends the list (`[]` to clear).
