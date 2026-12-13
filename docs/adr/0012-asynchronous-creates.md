# ADR 0012: Asynchronous creates poll through Carina

- Status: Accepted
- Date: 2026-12-14

## Context

Most SAKURA Cloud APIs create an object in the request that asks for
it. The Add-on API does not: `POST /<family>` returns `202` with a
resource group name and a deployment name, and an Azure deployment then
runs for minutes. `GET /<family>/{resourceGroupName}` returns `404`
until it finishes; `GET /<family>/status/{rg}/{deployment}` reports its
provisioning state. The Terraform provider waits inside its create
function, polling for up to five minutes.

A Carina provider must not wait inside a call: each create, poll or
resume is one short step under the host's per-call timeout. Instead, a
step can return pending with a provider-owned token, and the host calls
`poll_create` again after `poll_after_secs`, passing the original
request. The token must not contain request data or secrets, and it is
shared by every resource of the provider (`CarinaProvider::CreateToken`).

## Decision

- `CreateToken` (in `lib.rs`) replaces `Never` as the provider's create
  token. It has one variant, `Deploying`, which carries nothing, and it is
  an operation-phase token: the deployment is still the operation, not a
  read-back.
- An asynchronous create reports its identifier as soon as the API
  returns one (`attempt.issued(...)`), so Carina records the object even
  if the apply stops while it is pending. For Add-on the identifier is
  `<resource_group_name>/<deployment_name>`: the status endpoint needs
  the deployment name and the read response does not carry it.
- Each step checks the status once. Running: pending again, 15 seconds
  later. Succeeded: read the object back (pending again while it still
  `404`s, and for Front Door add-ons while the endpoint has no route).
  Failed or cancelled: fail with the identifier reported, so the
  user can delete the object. A transient error keeps the token
  (`preserve`) for another poll.
- `resume_create` (a pending create loaded from state) runs the same
  check.
- Updates and deletes stay synchronous (`Never` tokens) until an API
  needs otherwise.

## Consequences

- An apply that creates an add-on takes as long as the deployment; the
  host, not the provider, owns the deadline.
- Resource modules that create synchronously return
  `CreateStep<CreateToken>` but never build a pending step.
- An add-on whose deployment is still running reads as missing (its
  `GET` is `404`), so a plan made during that time shows it as to be
  created. Carina's pending-create state covers the apply that started
  it.
