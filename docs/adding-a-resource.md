# Adding a resource

This guide is for contributors (people and coding agents) adding a
SAKURA Cloud resource to the provider. The provider is meant to cover
every SAKURA Cloud API eventually, so the steps below are written to be
repeated many times. The Security Control resources are the reference
implementation:

| Resource | Shape it demonstrates | Module |
| -------- | --------------------- | ------ |
| `security_control.AutomatedAction` | Ordinary CRUD with a server-assigned ID | `src/automated_action.rs` |
| `security_control.EvaluationRule` | A fixed, server-defined object that can only be configured | `src/evaluation_rule.rs` |
| `security_control.Activation` | A per-project singleton that cannot be removed | `src/activation.rs` |
| `simple_mq.Queue` | A `/cloud/1.1` common service item; create needs a follow-up `PUT` for settings | `src/simple_mq_queue_resource.rs` |

Read [design.md](design.md) first for the layering. The short version:
a generated API client builds unsigned requests, a `Transport` signs and
sends them, and a resource module translates between Carina values and
API models.

## Vendor the API spec

1. Download the API's OpenAPI document from the
   [portal](https://manual.sakura.ad.jp/api/cloud/portal/) (sakumock ships
   copies under its `openapi/` directory when the portal is unreachable).
2. Save it unmodified as `openapi/<api>-api.yaml`. Never hand-edit a
   spec. If the generator cannot handle it, change the generator
   (`xtask/src/codegen.rs`) instead.

## Generate the client

1. Add the API to the `APIS` table in `xtask/src/codegen.rs`:
   `("<module>", "<api>-api.yaml")`. Use the snake_case API name as the
   module, for example `security_control`.
2. Run `mise run codegen`. It writes
   `carina-provider-sakura/src/generated/<module>.rs` with the types,
   `Client` and `DEFAULT_ENDPOINT`. Commit the result; CI fails when it
   is stale.
3. Add `src/<module>/mod.rs` that re-exports the client and declares
   the endpoint override variable, following `src/security_control/mod.rs`.
   Use the variable name the SAKURA Cloud SDKs and `sakumock env` use
   (`SAKURA_ENDPOINTS_<API>`).

## Wire the endpoint into the provider

For the first resource of a new API:

1. Add a `<module>_endpoint: String` field to `SakuraProvider`
   (`src/lib.rs`), initialised from `DEFAULT_ENDPOINT`, a
   `with_<module>_endpoint` builder for tests, and a
   `<module>()` accessor that returns the client.
2. Read the override variable in `initialize`.
3. If the API is served from a host other than `secure.sakura.ad.jp`,
   add it to `egress` in `src/main.rs`. Carina asks users to consent
   to egress changes, so keep the list minimal.
4. Add the endpoint to the table in [design.md](design.md) and in
   [the registry index](registry/index.md).

## Decide the resource's lifecycle

Most of the work is mapping the API onto Carina's create, read, update
and delete. Answer these before writing code, and write the answers in
the module's doc comment:

| Question | Typical answers |
| -------- | --------------- |
| What is the identifier? | The server-assigned ID (`automated_action_id`). A natural key when the object is fixed (`evaluation_rule_id`). A constant for singletons (`activation`). |
| What does create do? | `POST`. For objects that always exist, a `PUT` of the desired configuration. |
| What does delete do? | `DELETE`. When the API cannot delete, the closest "off" state (disable, deactivate), documented on the resource page. |
| Which attributes force replacement? | Everything the update API cannot change. Mark them `create_only()`. |
| Is the operation asynchronous? | If the API returns before the object is ready, return a pending step and finish it in `poll_create` (ADR 0012). `CreateToken` in `lib.rs` is shared by every resource; Add-on (`addon_resource.rs`) is the example. Never wait inside a call. |
| Is destroying it dangerous? | If deleting loses data or access that cannot be restored, or turns protection off, call `default_prevent_destroy()` ([ADR 0009](adr/0009-prevent-destroy-by-default.md)). |
| Is it zoned? | Many IaaS APIs are per zone. Model the zone as a required, create-only attribute and put it in the identifier, so two zones never collide. |

## Write the schema

Add the schema to `src/schema.rs` and list it in `resource_schemas()`
in `src/lib.rs`.

Naming:

- Resource type: `<service>.<PascalCaseNoun>`, named after
  terraform-provider-sakura ([ADR 0007](adr/0007-name-resources-after-terraform.md)):
  `sakura_security_control_automated_action` becomes
  `security_control.AutomatedAction`, and `sakura_simple_mq` (no noun)
  becomes `simple_mq.Queue`. Users write `sakura.<service>.<Noun>`.
  Generated client modules and endpoint variables keep the
  sacloud/guide endpoint key (`simple_mq_queue`, `secretmanager`).
- Attributes: snake_case versions of the API fields
  (`executionCondition` becomes `execution_condition`). Keep the API's
  vocabulary so users can map errors and the SAKURA Cloud docs back to
  the DSL. Rename only where the API name is unclear in a DSL (the
  `workflows` action is the block `workflow`).
- Constants: one `pub(crate) const <NOUN>: &str` per resource type.

Shapes:

- Required inputs: `AttributeSchema::required`. Optional inputs:
  `optional`, with `with_default` when the API has a default the user
  would otherwise see as drift (`is_enabled` defaults to `true`).
- Values the server decides: `provider_populated` (IDs, timestamps,
  limits). Do not echo them as inputs.
- Fixed string sets: `AttributeType::enum_` with the spec's values, so
  the editor completes them. Keep the list in one constant shared with
  the module (`RULE_IDS`), and add a unit test that every value parses
  into the generated enum. Users write enum values as bare identifiers,
  not quoted strings, and Carina maps underscores to the API's hyphens
  (`server_no_public_ip` is sent as `server-no-public-ip`). Document the
  underscore spelling.
- Unions (`oneOf` with a discriminator, such as `ActionDefinition`):
  one optional struct attribute per member plus a
  `FieldGroup::new(FieldGroupKind::ExactlyOne, [...])`. Users then write
  a block named after the kind instead of a type tag.
- JSON carried inside a string field (workflow `args`): expose it as a
  map of a recursive `JsonValue` definition (`with_def` + `ref_`, see
  `json_value()` in `schema.rs`), encode it on the way out and decode it
  on read. Compare decoded values, not strings, so spacing and key
  order are not drift.
- Write a `with_description` for every attribute. The descriptions are
  what users see in the editor.

## Write the resource module

Create `src/<resource>.rs` with `read`, `create`, `update` and `delete`
functions and add them to the four `match` blocks in `src/lib.rs`.

- Read attributes through `attrs::Attrs`. It gives one view over desired
  `Value`s and persisted `PersistedValue`s, with typed getters and
  consistent error messages.
- Build the request from the generated types. When a generated union is
  untagged, serialising a JSON object and decoding it into the union is
  acceptable (see `evaluation_rule.rs`); otherwise construct the types
  directly.
- Report observed attributes only from the API response, never from
  the request. Omit optional values the API does not return, and pick
  one canonical form when the API has two (an empty list and a missing
  list both mean "every zone", so only non-empty lists are reported).
- `update` applies `request.state_after_patch()` and sends the whole
  object. Reject keys that cannot change in place with
  `attrs::check_patch_keys`.
- Map every API error through `errors::provider_error`.
- Treat "not found" on delete as success.

Choosing the create verdict matters, because it decides whether Carina
tracks an object:

| Situation | Verdict |
| --------- | ------- |
| Input invalid, or the API rejected the request (`!error.outcome_unknown()`) | `attempt.not_created(...)` |
| Success | `attempt.issued(identifier, Sent::AllRequestAttributes).succeeded(attributes)` |
| Outcome unknown, identifier known in advance | `issued(...).identifier_reported(observation, error)` with a fresh read as the observation |
| Outcome unknown, identifier assigned by the server | Look for the object; adopt it if exactly one matches, otherwise `not_created` with a message naming what to check (see `automated_action.rs`) |

Never read credentials in a resource module. Requests are unsigned until
the `Transport` sends them.

## Test it

- **Unit tests** in the module (`#[cfg(test)] mod tests`) for pure
  logic: enum parsing, union selection, validation errors.
- **Schema test**: add the type to `resource_schemas_validate` in
  `src/tests.rs`. Schema validation runs there, so a schema mistake
  fails `cargo test` rather than `carina`.
- **sakumock tests** in `carina-provider-sakura/tests/`. Every API call
  the resource makes needs one. Cover create, read (equal to the create
  result), each kind of update, delete, and delete of an already deleted
  object. Use `tests/sakumock_security_control_resources.rs` as the
  template.
- Start the API's sakumock service with
  `Sakumock::start_service("<service>")` from `tests/support/mod.rs`
  (`Sakumock::start()` is the Security Control shortcut). Point the
  provider at `mock.endpoint()` with its `with_<module>_endpoint`
  builder. `create`, `read`, `update` and `resource_id` in the same
  module drive the provider the way Carina does.
- If sakumock does not implement the API, say so in the PR and add the
  gap to [the SAKURA Cloud feedback](feedback/sakura-cloud/tooling.md) under a
  sakumock heading.

- **End-to-end tests** in `e2e/` load the built component into Carina's
  real host and CLI (see [e2e/README.md](../e2e/README.md)). Add the new
  resource's create/read/update/delete to `e2e/tests/carina_host.rs`,
  using DSL values as users write them (enum identifiers, blocks).
  For a new API, add a `SAKUMOCK_E2E_<API>_ENDPOINT` constant in
  `src/transport.rs` (the shared test listener plus the API's
  `sakumock all` path prefix) and set it in `SakumockE2eProvider`.
  `e2e/tests/docs_examples.rs` checks every `crn` snippet automatically.

Run `mise run ci` and `mise run e2e` before opening a PR.

### Check the `.crn` with the Carina CLI

`carina validate` and `carina plan` need no credentials as long as
there is no state to refresh, so every example and documentation
snippet can be checked against the real schema. Install the CLI at the
revision pinned in `Cargo.toml`, build the component, and run it on a
scratch copy of the example:

```bash
cargo install --locked --git https://github.com/carina-rs/carina \
  --rev <rev from Cargo.toml> carina-cli
mise run wasm
mkdir -p /tmp/try && cp examples/security-control/main.crn /tmp/try/
# point `source` at file://$PWD/target/wasm32-wasip2/release/carina-provider-sakura.wasm
cd /tmp/try
carina init --accept-egress <source> --accept-credentials <source>  # as carina init prints it
carina validate .
carina plan .
carina fmt --check .
```

`apply` and `plan` against existing state need credentials: run them
through `carina-sakura` with a service principal key (see
[registry/index.md](registry/index.md#authentication)).

## Document it

Each resource gets a user-facing page; a resource without one is not
finished.

1. Add `docs/registry/resources/<api>_<noun>.md` (snake_case slug).
   The file must start with `# sakura.<api>.<Noun>` on line 1; this is
   the Carina registry's
   [docs bundle](https://github.com/carina-rs/carina/blob/main/site/src/content/providers/writing/docs-bundle.md)
   format, so the directory can be packed and published as it is. Use
   the existing pages as the template: Example, Arguments (with a
   "Change" column saying in place or replaces), Attributes, Lifecycle,
   Import.
2. Say plainly what delete does when it is not a real delete.
3. Link the page from the table in `docs/registry/index.md` and list the
   resource in `README.md`.
4. Extend or add an example under `examples/`. Run every `crn`
   snippet, on the resource page and in the example, through
   `carina validate` (see [Check the `.crn`](#check-the-crn-with-the-carina-cli)).
5. Link only to pages inside `docs/registry/` or to `https` URLs from
   registry pages; the registry drops other links.

## Record what was hard

If the API spec, the SAKURA Cloud docs, sakumock or Carina made the
resource harder than it should be, add a dated entry with references to
the API's file under [feedback/sakura-cloud/](feedback/sakura-cloud/README.md)
(with a proposal when the fix is clear) or
[feedback/carina.md](feedback/carina.md). Record decisions with lasting
consequences as an ADR under `docs/adr/`.

## Checklist

- [ ] Spec vendored unmodified in `openapi/`; client regenerated
- [ ] Endpoint field, override variable and egress host (new API only)
- [ ] Lifecycle decisions written in the module doc comment
- [ ] Schema with descriptions, listed in `resource_schemas()`
- [ ] Resource module wired into `lib.rs`
- [ ] Unit tests and sakumock tests for every API call
- [ ] Registry page, index and README entries, example
- [ ] Every `crn` snippet passes `carina validate`
- [ ] Feedback entries for anything that was hard
- [ ] `mise run ci` passes
