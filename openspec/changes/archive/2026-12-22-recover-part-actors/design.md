# Design

## Context

A harness owns an actor map keyed by identity. Work selects the session and memory view. Mailboxes already serialize each identity, but a closed mailbox has no recovery path. Peer rounds use shared harness borrows and run concurrently.

## Goals / Non-Goals

Keep one worker at a time per identity and retain the existing per-session semaphore. The actor map, mode, role coverage and memory authority continue to follow normal topology publication. The proposal defines the other scope boundaries.

## Decisions

- Serialize dispatch and worker replacement inside each actor slot. This keeps peer concurrency without a harness-wide lock, background supervisor or polling loop. Await an ended task before installing its successor. Preserve FIFO cleanup for live workers.
- Count up to three replacements for the lifetime of a continuously registered slot. Three tolerates transient losses while limiting repeated provider failures. Resetting on each successful turn would allow unlimited churn. Report exhaustion until the actor leaves the roster or the harness is reopened.
- Never retry a request on worker loss. A lost response channel cannot establish whether the request, a memory mutation or a usage observation was accepted. Preserve incomplete ledger evidence and normal memory reconciliation. Typed silence and memory failures avoid inferring stalls from text or imposing an actor-wide timeout.
- Pause the provider silence window during event accounting and give each independent sizing probe its own window. An in-progress observer owns the wait until it succeeds or returns a typed error. A single timer over all context probes could cancel a progressing search.
- Record projected lifecycle facts alongside existing events. Terminal and Run consume the same closed vocabulary so arbitrary panic and provider text stay private.

## Risks / Trade-offs

- [Repeated recovery consumes capacity] → join each failed task and reuse the original permits. Saturate two real sessions throughout the load fixture.
- [A dropped caller hides a failed actor] → drain or later admission observes termination and consumes the same bounded recovery count.
- [Timing tests depend on machine speed] → use observed admissions and releases for load and a controlled clock for silence.

## Operational surface

The existing terminal and Run output report worker losses and replacement counts. The event stream keeps its existing bounded channel and lag signal. Each session uses its configured parallel permits. There is no new process, listener, secret, binary, platform exception or deployment change.
