# Feedback for SAKURA Cloud: Simple Notification (`/commonserviceitem`)

Part of the [SAKURA Cloud feedback](README.md). Proposals give the
problem, its impact on infrastructure as code and the suggested change;
observations are the dated log (JST) behind them.

## Proposals

Cross-cutting proposals that also apply here: [Defined `PUT` semantics for omitted fields](README.md#8-defined-put-semantics-for-omitted-fields), [Filters as real query parameters](README.md#13-filters-as-real-query-parameters), [Discriminated unions](README.md#18-discriminated-unions).

### 9. Do not require read-only or unmanaged fields in requests

**Problem.** Simple Notification `CommonServiceItemRoutingSettings`
requires `PriorityRank`, which is `readOnly: true`, in `POST` and `PUT`.
`Icon` is required in `POST` and `PUT`.

**Impact on IaC.** Tools must send a rank they do not manage (Terraform
and this provider send `1`), and must send `Icon: null`, which clears an
icon set in the control panel.

**Proposal.** Use separate request schemas without `PriorityRank` (or
document what a sent rank does), and make `Icon` optional on `PUT`,
meaning "keep".

## Observations

- **A read-only field is required in requests (2026-12-13).**
  `CommonServiceItemRoutingSettings` in
  `openapi/simple-notification-api.yaml` lists `PriorityRank` under
  `required` and marks it `readOnly: true`, and the same schema is used
  in `POST` and `PUT` bodies. Generated clients then make every caller
  send a rank: this provider's typify types do, and the Terraform
  provider sends `1` through its Go client. Either the request schemas should not
  require it, or the docs should say what a sent rank does.
- **`Settings` is an undiscriminated `oneOf` (2026-12-13).** The three
  settings shapes are told apart only by their required fields, while
  `Provider.Class` on the item says which one applies. A discriminator,
  or one request/response schema per class, would give clearer errors.
- **`Icon` is required in `POST` and `PUT` (2026-12-13).** A client
  that does not manage icons has to send `Icon: null`, which clears an
  icon set in the control panel. Making it optional on `PUT` (keep when
  omitted) would let tools leave it alone.
- **The list filter lives in the description again (2026-12-13).** As
  for SimpleMQ, `?{"Filter":{"Provider.Class":"saknoticegroup"}}` is
  documented only in prose.
