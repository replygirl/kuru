# Design

## Context

npm associates a package with its scope. The public maintainer list describes
individual accounts and cannot prove which workflow may publish.

## Decisions

Match the full scoped name returned by the fixed HTTPS registry in the shared
inspection function. Preserve version order, tag, inventory and integrity
checks. Keeping a separate personal allowlist would tie release automation to
membership changes without proving workflow access.

## Operational surface

The plan still reads anonymous metadata on the Ubuntu runner. Only the existing
post-release npm job receives a publisher identity. No new credentials, runner
dependencies, network destinations or native payloads are required.

## Integration contract

Require the exact name `@replygirl/kuru`, a populated version inventory and
valid tag metadata. Personal maintainer entries have no role in this decision.
npm checks the environment-bound trusted publisher when the client requests
publication.

## Risks / Trade-offs

A valid registration can have a misconfigured publisher. Document this limit
and retain the dedicated job's authentication failure reporting.
