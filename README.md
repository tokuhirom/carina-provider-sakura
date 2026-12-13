# carina-provider-sakura

SAKURA Cloud provider for [Carina](https://github.com/carina-rs/carina).

## Status

Pre-release. The provider ships as a `wasm32-wasip2` component built with
the Carina plugin SDK (Carina v0.18.0, protocol 28). See
[`docs/design.md`](docs/design.md) for the design and
[`docs/adr/`](docs/adr/) for recorded decisions.

> [!IMPORTANT]
> The component cannot authenticate to SAKURA Cloud yet: Carina's plugin
> SDK has no way to register SAKURA Cloud credentials. The provider will
> authenticate with service principal keys only
> ([ADR 0002](docs/adr/0002-service-principal-keys-only.md)). Until
> that lands upstream every API call fails with a clear error. The
> provider logic is verified against [sakumock](https://github.com/sacloud/sakumock).

## Resources

| Carina resource | What it manages |
| --------------- | --------------- |
| [`sakura.security_control.Activation`](docs/registry/resources/security_control_activation.md) | Turning Security Control on for the project |
| [`sakura.security_control.EvaluationRule`](docs/registry/resources/security_control_evaluation_rule.md) | Which Security Control checks run, and on what |
| [`sakura.security_control.AutomatedAction`](docs/registry/resources/security_control_automated_action.md) | Notifications or workflow runs triggered by findings |

Start with the [provider overview](docs/registry/index.md) (installing,
authentication, endpoints) and the
[Security Control example](examples/security-control/main.crn).
Contributors adding resources should read
[docs/adding-a-resource.md](docs/adding-a-resource.md).

## Development

Tools and tasks are defined in `mise.toml` and pinned in `mise.lock`.
Install [mise](https://mise.jdx.dev/), then:

```sh
mise install          # Rust toolchain (with wasm32-wasip2) and sakumock
mise run test         # unit tests + sakumock-backed tests
mise run lint         # cargo fmt --check + clippy
mise run wasm         # build the WASM component
mise run ci           # everything CI runs
mise tasks            # list all tasks
```

`rust-toolchain.toml` pins the same Rust version for plain `rustup` users;
keep the two in sync.

### Testing against sakumock

Tests under `carina-provider-sakura/tests/` start
`sakumock security-control` on a free loopback port. They use
`SAKUMOCK_BIN`, or `sakumock` on `PATH` (mise provides it), and are skipped
when neither is available. `mise run test` sets `SAKUMOCK_REQUIRED=1`, which
makes a missing binary a failure.

### Updating tools

Change the version in `mise.toml`, then run `mise run lock` and commit
`mise.lock`. CI fails when `mise.lock` is stale.

### API specifications

`openapi/` holds the SAKURA Cloud portal OpenAPI specifications the API
clients are written against
(<https://manual.sakura.ad.jp/api/cloud/portal/>). They are copied as
published; refresh them from the portal rather than editing them.
