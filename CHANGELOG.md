# Changelog

## [v0.5.1](https://github.com/tokuhirom/carina-provider-sakura/compare/v0.5.0...v0.5.1) - 2026-12-29

## [v0.5.0](https://github.com/tokuhirom/carina-provider-sakura/compare/v0.4.1...v0.5.0) - 2026-12-27

### Breaking changes
- Build with Rust 1.100.1; Carina v0.23.1 or later is required by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/81
### Documentation
- Re-check the Carina feedback against v0.23.0 by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/90

### Upgrade notes
- This release requires Carina v0.23.1 or later. Upgrade Carina first, then change the provider's `version` constraint to `'~0.5'` and run `carina init --upgrade`.
- Projects that stay on Carina v0.21.0 to v0.23.0 should keep `'~0.4'`.
- Coming from Carina v0.18.0 or v0.19.0, follow the upgrade notes of v0.4.0 first.

## [v0.4.1](https://github.com/tokuhirom/carina-provider-sakura/compare/v0.4.0...v0.4.1) - 2026-12-25

### Documentation
- Add v0.4.0 upgrade notes and fix the provider version in the install example by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/88

## [v0.4.0](https://github.com/tokuhirom/carina-provider-sakura/compare/v0.3.0...v0.4.0) - 2026-12-24

### Breaking changes
- Support Carina v0.22.0 (protocol 30) and keep bearer_token out of plans; Carina v0.21.0 or later is required by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/85
### New resources and features
- Read the access token from SAKURA_BEARER_TOKEN by default: bearer_token can be omitted, and carina init asks for consent by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/87
### Documentation
- Record why components built with Rust 1.100 cannot be loaded by Carina by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/86

### Upgrade notes
- This release requires Carina v0.21.0 or v0.22.0.
- A `version` constraint such as `'~0.1'` or `'~0.3'` does not match this release. Change it to `'~0.4'`.
- Coming from Carina v0.18.0, run `carina init --upgrade` with Carina v0.21.0 first, then move to v0.22.0, which cannot read the older `carina-providers.lock` format. Make saved plans again.
- `carina init` now asks to let the provider read `SAKURA_BEARER_TOKEN`. Non-interactive runs also need `--accept-credentials github.com/tokuhirom/carina-provider-sakura`.
- The `bearer_token` line in the provider block can be removed when it reads `SAKURA_BEARER_TOKEN`.

## [v0.3.0](https://github.com/tokuhirom/carina-provider-sakura/compare/v0.2.0...v0.3.0) - 2026-12-14

### New services
- Add API Gateway: subscriptions, services and routes by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/38
- Support Monitoring Suite: add sakura.monitoring_suite.LogStorage, MetricStorage, TraceStorage, LogRouting and MetricRouting by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/42
- Add Networking Suite support (sakura.networking_suite.SubnetGroup, Subnet, Address) by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/63
- Add CloudHSM support: cloudhsm.CloudHSM, Client, Peer and License by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/64
- Add Add-on support: addon.Ai, Datalake, Dwh, Etl, Query, Search and Streaming by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/66
### New resources and features
- Add sakura.apigw.Group and sakura.apigw.User, and authorized_group_ids on sakura.apigw.Route by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/40
- Add sakura.apigw.Domain and sakura.apigw.Cert (API Gateway custom domains and certificates) by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/41
- Add sakura.iam.GroupMembership to manage the users in an IAM group by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/58
- Add Monitoring Suite alert resources (AlertProject, AlertRule, AlertLogMeasureRule, AlertNotificationTarget, AlertNotificationRouting) by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/59
- Add sakura.monitoring_suite.Dashboard by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/60
- Add sakura.apigw.Oidc and OIDC authentication (oidc_id) for sakura.apigw.Service by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/61
- Add request_transformation and response_transformation to sakura.apigw.Route by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/62
- Add Add-on Front Door resources: addon.Cdn, addon.Ddos and addon.Waf by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/67
### Documentation
- Record that IaaS is not supported for now (ADR 0011) by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/57
- Document that Workflows are not supported (ADR 0010) by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/65
- Add a review guideline for IaC-friendly APIs (Japanese) by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/69

## [v0.2.0](https://github.com/tokuhirom/carina-provider-sakura/compare/v0.1.2...v0.2.0) - 2026-12-13

### New services
- Add EventBus process configurations, schedules and triggers by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/22
- Add IAM resources: projects, folders, groups, service principals and their keys by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/27
- Add Object Storage: buckets, bucket encryption and replication configs, permissions by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/33
### New resources and features
- Add IAM policies: sakura.iam.Policy and sakura.iam.OrganizationIdPolicy by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/29
### Documentation
- Split SAKURA Cloud feedback per API and add proposals to relay upstream by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/30
- Write SAKURA Cloud feedback in Japanese and mark all feedback as AI-drafted by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/31
- Remove numbers from Markdown section headings and forbid them by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/32

## [v0.1.2](https://github.com/tokuhirom/carina-provider-sakura/compare/v0.1.1...v0.1.2) - 2026-12-13

### Other changes
- Add KMS key and Secret Manager vault; name resources after Terraform by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/17
- Add sakura.secret_manager.Secret by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/19
- Add Simple Notification destinations, groups and routings by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/21
- Authenticate with service principal keys via a Go wrapper by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/20

## [v0.1.1](https://github.com/tokuhirom/carina-provider-sakura/compare/v0.1.0...v0.1.1) - 2026-12-13

### Other changes
- Add sakura.simplemq.Queue by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/14

## [v0.1.0](https://github.com/tokuhirom/carina-provider-sakura/commits/v0.1.0) - 2026-12-13

### Other changes
- Lay the provider foundation with Security Control activation by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/1
- Add mise.toml with pinned tools and development tasks by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/2
- Decide to authenticate with service principal keys only by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/3
- Move agent guidance to AGENTS.md by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/4
- Collect upstream feedback for Carina and SAKURA Cloud by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/6
- Generate API clients from OpenAPI with an in-repo generator by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/5
- Add EvaluationRule and AutomatedAction resources with user docs by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/7
- Add a release workflow (provider-release + tagpr) by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/8
- Fix enum spelling in docs and example; document CLI checks by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/9
- Restore README and smoke-test EvaluationRule by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/11
- Model workflow args as a map; document CEL conditions by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/10
- Add end-to-end tests in Carina's real host and CLI by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/12
