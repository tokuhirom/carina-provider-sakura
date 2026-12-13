# ADR 0011: Do not support IaaS for now

- Status: Accepted
- Date: 2026-12-13

## Context

The provider generates its API clients from OpenAPI specs (ADR 0003)
and tests every API call against sakumock. The newer SAKURA Cloud
services (Security Control, IAM, Monitoring Suite, API Gateway and so
on) have both.

The IaaS API (`/cloud/zone/<zone>/api/cloud/1.1`: servers, disks,
switches, routers, load balancers, archives, and so on) has neither.
It is the oldest and largest part of SAKURA Cloud. Its tools
(usacloud, terraform-provider-sakura, sacloud/iaas-api-go) are built on
hand-written models, and it is zoned. Supporting it would mean writing
and maintaining a client and a mock by hand, which neither fits the
generator nor the testing rule.

## Decision

The provider does not support IaaS resources for now (maintainer
decision, 2026-12-13). Users manage IaaS with the existing tools
(terraform-provider-sakura, usacloud).

Resources that only refer to IaaS objects by ID (for example a routing
that names a server's resource ID) stay in scope: their attributes take
the ID as a string.

Revisit this when SAKURA Cloud publishes an OpenAPI spec for IaaS, or
when sakumock covers it.

## Consequences

- AppRun (dedicated) infrastructure that needs IaaS networking stays
  blocked on this (issue 49).
- `docs/adding-a-resource.md` keeps its notes on zoned APIs for the
  zoned services that do have specs.
- APIs that have specs in sacloud-sdk-go but no sakumock (NoSQL,
  dedicated storage) are a separate question (issue 56).
