# Design

## Context

The policy path chooses which reply may reach the actor and whether its
author may be named. The bounded tool path handles mandatory receipt
limits, projection and replay. Both govern a single continuation.

## Goals / Non-Goals

Preserve the declared visibility, stable actor identity, mandatory input
preflight, result budget and confirmed tool outcomes. No new policy syntax,
extra model requests, message kinds or changes to memory ownership.

## Decisions

- Keep the request grant and the computed projection allowance on the
  existing batch. Recomputing permissions after a call can change what a
  settled receipt reveals.
- Apply permission checks before projection. Emitting a second user message
  would evade the result allowance and could leak a withheld reply.
- Treat an omitted page as a new read. Remember the actual replying peer
  and whether a retained result names it in the same temporary capture.
  Refuse the page when the current rule withholds its content or attribution.
  This leaves the original receipt and private history intact and avoids
  changing byte offsets by rewriting a retained result.
- Reuse grant-bound receipt writes on candidate memory. A separate namespace
  builder could direct a receipt outside its admitted layout.

## Seam ownership

The mode issues grants. The runtime validates them, routes allowed replies
and retains the original observation through recovery. The connector owns
projection and size accounting. The memory facade owns the selected store,
view and checked namespaces.

## Risks / Trade-offs

- [Output leaks an anonymous sender] → Check both successful and withheld
  consultations in the exact next model request.
- [Window overspend] → Keep paged reads, compaction and mandatory overflow
  coverage alongside the visibility tests.
- [Changed authority during recovery] → Verify actor loss and pending tool
  outcomes against the original batch.
