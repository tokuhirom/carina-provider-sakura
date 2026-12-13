# ADR 0010: Leave application deploys to deploy tools

- Status: Accepted
- Date: 2026-12-13

## Context

AppRun runs containers as applications. Each application has versions:
an image with its environment, resources and probe. Deploying is
creating a new version and moving traffic to it.

In AppRun (shared), the application and its versions are one object.
`PATCH /applications/{id}` creates a new version for any change, even of
`max_scale` alone, and the request carries the whole component
definition, including the registry password and secret values. A
resource that managed the application would therefore deploy on every
apply that touched it, and would fight a deploy tool that ships new
images. The first implementation (pull request 35, closed) did exactly
that: every update deployed a version that took all the traffic.

The maintainer's view: application versions are not something to manage
with IaC. They belong to deploy tools that run from the application's
repository and CI, such as SAKURA Cloud's own tooling or
[apprun-cli](https://github.com/fujiwara/apprun-cli). This is the same
split as Terraform with ecspresso on AWS: Terraform builds the cluster,
network and IAM; the deploy tool owns the service, task definitions and
rollouts.

Carina could support the other pattern, where it creates the
application and later ignores the deployed fields with
`directives { ignore_changes = [components] }`. In AppRun (shared) that
leaves almost nothing for Carina to own after creation, while still
making it write the first version.

## Decision

The provider manages infrastructure that applications run on, not the
applications, their versions or their traffic.

- AppRun (shared): no application resource. Applications, versions,
  traffic splitting and the per-application packet filter are left to
  deploy tools.
- AppRun (dedicated): only the infrastructure is in scope, namely
  clusters, auto scaling groups, load balancers and certificates.
  Applications and versions (`/applications`,
  `/applications/{id}/versions`) are not, even though
  terraform-provider-sakura has `sakura_apprun_dedicated_application`
  and `sakura_apprun_dedicated_version`.
- The same rule applies to other services: a resource whose updates
  deploy code or roll out a new version stays out, unless the maintainer
  decides otherwise in an ADR.
- Workflows: no resources. A workflow's runbook (its definition) is
  code that runs, and each change of it is a new revision, so it
  belongs to deploy tools like application versions do. The maintainer
  decided (2026-12-13) to leave out the workflow itself, its revision
  aliases and its subscription, which terraform-provider-sakura has as
  `sakura_workflows`, `sakura_workflows_revision_alias` and
  `sakura_workflows_subscription`.

Resources the applications depend on remain in scope: IAM, Secret
Manager secrets, KMS keys, Object Storage, container registries and so
on. Deploy tools reference them.

## Consequences

- An apply never deploys an application or moves its traffic, and never
  reverts a deploy made by another tool.
- Users who want everything in one tool cannot manage AppRun (shared)
  with Carina at all; they use a deploy tool for it.
- This differs from terraform-provider-sakura, which has resources for
  AppRun (shared) applications, AppRun (dedicated) applications and
  versions, and Workflows.
- Observations from the closed prototype stay in
  `docs/feedback/sakura-cloud/apprun-shared.md`.
