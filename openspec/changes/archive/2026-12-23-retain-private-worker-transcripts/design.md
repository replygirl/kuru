# Design

## Context

Project memory already supports session-bound typed messages, checkpoints that include a state update, revision-pinned reads and an explicit project purge. Ordinary transcript reads follow public turn entries. Actor history uses its own declared layout.

## Goals / Non-Goals

Keep worker content in that same checked project lifecycle. This change does not schedule work, expose a new actor capability, introduce a separate retention policy or grant operator access through a model tool.

## Decisions

- Address a worker by an opaque checked identifier within its originating session. An ordinary part namespace would make its messages eligible for actor context. A public transcript row would copy them into exports and forks.
- Store a bounded index record and session-attributed messages in one checkpoint. A separate sidecar would need independent recovery, sealing, deletion and backup policies.
- Read the selected header and entries at one committed revision. Re-reading the newest head for each page could splice later commands into an earlier review.
- Keep the write handle local to one worker lifetime. Incomplete work remains inspectable after a disconnect without granting a reopened reader permission to continue the task.

## Risks / Trade-offs

- [A stale cursor points elsewhere] → Check scope, session, worker and revision on each page.
- [A worker fails before its final checkpoint] → Report the last confirmed state without inferring success.
- [Sealed project memory or a restored store] → Keep user and provider content inside checked message and state values. Use the retained logical history scope.
- [New costs for ordinary turns] → Create records only for admitted workers. Read no index during ordinary provider dispatch.

## Operational surface

The existing project owner, read attachment, store lifecycle and project purge own all effects. There is no additional process, socket, key store or migration.

## Integration contract

Project-only private state and typed session messages travel through existing checked memory calls. Read endpoints return bounded, revision-bound projections. No worker record enters a public turn, a session fork or a provider request through these APIs.
