# Changelog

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
- Document that AppRun applications and versions are left to deploy tools (ADR 0010) by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/36

## [v0.2.0](https://github.com/tokuhirom/carina-provider-sakura/compare/v0.1.2...v0.2.0) - 2026-12-13

### New services
- Add EventBus process configurations, schedules and triggers by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/22
- Add IAM resources: projects, folders, groups, service principals and their keys by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/27
### New resources and features
- Add IAM policies: sakura.iam.Policy and sakura.iam.OrganizationIdPolicy by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/29
### Documentation
- Split SAKURA Cloud feedback per API and add proposals to relay upstream by @tokuhirom in https://github.com/tokuhirom/carina-provider-sakura/pull/30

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
