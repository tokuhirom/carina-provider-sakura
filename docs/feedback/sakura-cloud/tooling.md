# Feedback for SAKURA Cloud: sakumock, sacloud/guide and sacloud-sdk-go

Part of the [SAKURA Cloud feedback](README.md). Proposals give the
problem, its impact on infrastructure as code and the suggested change;
observations are the dated log (JST) behind them.

## Proposals

### 21. Bearer tokens in sakumock

**Problem.** sakumock v0.17.0 accepts only HTTP Basic on the SimpleMQ
control plane (`simplemq/route.go`, `basicAuthMiddleware`). NoSQL and
dedicated storage specs exist in sacloud-sdk-go but have no mock.

**Impact on IaC.** Clients that use service principal keys cannot test
against sakumock without rewriting headers.

**Proposal.** Accept any non-empty bearer token wherever Basic is
accepted, and add mocks for the remaining services.

## Observations

### sakumock coverage

- **The SimpleMQ control plane accepts only HTTP Basic (2026-12-13).**
  sakumock v0.17.0 wraps every `/commonserviceitem` route in
  `basicAuthMiddleware` (`simplemq/route.go`), which answers `401` to
  `Authorization: Bearer ...`. A client that authenticates with a
  service principal key sends a bearer token, so it cannot use sakumock's
  SimpleMQ control plane as it is; the Security Control mock checks no
  credentials at all. This repository's end-to-end test rewrites the
  header in a proxy. Accepting any non-empty bearer token, as the
  data plane does, would let service-principal clients test unchanged.

- **sacloud-sdk-go has specs that sakumock does not serve (2026-12-13).**
  sacloud-sdk-go v0.9.0 vendors OpenAPI documents for NoSQL
  (`api/nosql/openapi`) and dedicated storage (`api/dedicated-storage`),
  which have no sakumock service. Resources for them could only be
  tested against hand-written fakes.

### sacloud/guide (profile spec)

- **Typos and a key-name mismatch in the profile spec (2026-12-13).**
  `profile/README.md` in <https://github.com/sacloud/guide> writes
  `~/config/sakura/current` (missing the leading dot of `.config`) and
  "profila-name". The v0 table names the key `ServicePrincipalKeyKID`,
  while the v0 example `profile/v0.json` uses
  `ServicePrincipalKeyID`.
- **Profile selection precedence is not specified (2026-12-13).** The
  guide defines where profiles live and the `current` file, but not how
  `SAKURA_PROFILE`, a tool flag or a tool attribute rank against
  `current`. We followed sacloud-sdk-go `common/saclient` (flag >
  `SAKURA_PROFILE` > tool attribute > `current` > `default`); stating
  this in the guide would keep third-party tools consistent.

### sacloud-sdk-go

- **No `current` file means no profile, not `default` (2026-12-13).**
  The profile guide says the default profile name is `default`, but
  sacloud-sdk-go v0.9.1 (`common/saclient/parameter.go`,
  `populateProfileName`) loads a profile only when a flag,
  `SAKURA_PROFILE`, a Terraform attribute or a `current` file names one.
  A user with only `~/.config/sakura/default/config.yaml` gets no
  credentials. `carina-sakura` works around it by setting
  `SAKURA_PROFILE=default` for the SDK when `default` exists and nothing
  else selects a profile.
