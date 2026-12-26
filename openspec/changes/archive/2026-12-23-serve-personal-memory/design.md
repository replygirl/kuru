# Design

## Context

A project service verifies the canonical project, owns its directory through reap and admits independently authenticated clients. A retained private identity now provides a stable, non-project address. Project scope also appears in store locks, activation, inspection, legacy import, service discovery and receipt recovery.

## Goals / Non-Goals

- Preserve project checks and native ownership. Give private personal storage the same election and receipt semantics through a narrower interface.
- Keep the user choice, mode grants, maintenance commands and mixed-scope dream decisions for their owning changes.

## Decisions

- Split project and personal checks at admission. A personal root cannot pass through Git resolution or stand in for a workspace. The checked data directory, scope and native identity must agree before service discovery or creation.
- Put the personal database and its service and lifecycle controls under the digest directory beside the marker. Sharing the project's physical root would collide when digests coincide and could expose a store to project maintenance. Retain the current schema and skip the legacy import path.
- Bound the personal facade to declared note and store addresses. Check the operation family and physical namespace at the owner as well. A raw project handle could otherwise admit session operations or project state without a valid driver.
- Reuse the private service, write outcomes and recovery of an existing instance. A second client loop would duplicate rollback, cancellation and lifecycle rules. Personal admission uses the existing scope and path fields of protocol 2.16. Earlier owners refuse the scope during project validation.

## Integration contract

A trusted caller supplies a retained identity and obtains a bounded personal handle. A project handle cannot open personal scope. An attached client owns no process lifetime. On loss, only a validated successor over the same physical instance can prove an earlier write.

## Risks / Trade-offs

- A renamed or missing marker could redirect requests. Recheck retained evidence before use and bind the service to its exact selected store.
- Personal ownership could become a second project driver. Reject unrelated operation families at the private transport and use distinct project-only constructors.
- Reusing storage paths could conflate cleanup or trigger import. Test independent roots, foreign data, changed authority, fresh opens and concurrent clients.
