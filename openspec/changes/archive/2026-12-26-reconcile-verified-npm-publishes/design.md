# Design

## Context

Windows reaches the staged npm test before any other task compiles the application. The native task currently relies on incidental speech preparation. In the publisher, an immediate read of the common package URL can still report a previous inventory. Dropping every client diagnostic makes it hard to distinguish delayed visibility, rejection and authentication failure.

## Decisions

- Declare both native build dependencies in delivery's existing mise task so all invocations share the same ordering.
- Use the registry's write-oriented metadata query, as in the pinned client's deprecate and unpublish commands. Retry only absence with bounded pauses. Reject conflicting identity, owner, precedence, expected integrity or launcher state immediately.
- Drain a bounded stderr tail and classify known npm codes. Expose only fixed explanations and process status. Never forward the original stream or untrusted error text.
- Allow a slow client to make progress across stages. A silence guard longer than the client's normal HTTP request budget replaces the independent cap on total elapsed child time. Always recheck the immutable version after the child settles.

## Risks / Trade-offs

A registry can lag longer than the observation window. In that case stop and verify publicly before rerunning the failed job. Preserve prior matching versions, newer-version refusal, original release selection and launcher-last ordering. No new tag, write retry or publisher credential is introduced.

## Operational surface

Native release runners on macOS, Linux and Windows still use package-owned preparation and the pinned client. Only the existing GitHub-hosted Ubuntu publishing job receives its configured environment and OIDC access. Local tests use fixed synthetic values with a disposable loopback listener and no live issuer or public registry mutation.

## Integration contract

Public metadata carries the expected owner, exact package and version, `dist.integrity` and tags. The publisher compares this record to the immutable six-file candidate before each next write. Client status can explain failure, but only the registry can confirm a publication.
