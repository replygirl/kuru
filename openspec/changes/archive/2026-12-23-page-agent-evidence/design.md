# Design

## Context

Agent sessions and their turn journals are already committed atomically at each turn boundary. A listener needs an exact count and a small newest-first window over retained evidence while the project remains writable.

## Goals / Non-Goals

Keep one authoritative history and bounded attachment traffic for listing. Preserve ordinary state-page behavior. Leave client authentication, endpoint affinity, final sorting and public response construction to the runtime.

## Decisions

- Reuse the state cut's immutable SQL reader, ordering, frame checks and close behavior. A separate mutable task index would require recovery and atomic publication with every turn.
- Constrain projected reads to the project's checked history scope on main. Tie continuations to both the projection and captured cut so callers cannot mix pages.
- Decode only the stored identifiers, binding, target, transition and outcome evidence on the owner. Transferring entire journals would send private provider events and long histories for every task. Selected bodies remain available through existing point reads on the same revision.

## Risks / Trade-offs

An exact count still requires scanning matching records. Limit each read by page and bound the SQL key range so other projects and families of state do not add payload. Evidence alone never proves access. The runtime must compare the exact session, journal and endpoint before revealing selected text.

## Integration contract

Advance the private protocol to 2.17 for one immutable, attachment-owned state-cut operation. Reuse the existing state page response and progress support. The operation checks both handle ownership and the checked history scope. No schema migration or write capability is needed.

## Operational surface

Refresh the protocol pin through the existing contract test and verify it again without recording. Old clients and incompatible services retain normal refusal and recovery. The operation adds no public command or startup work.
