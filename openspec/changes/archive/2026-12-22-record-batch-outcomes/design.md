# Design

## Context

The actor already stores each completed provider proposal. Today a matching private tool result is appended only as the next actor prompt starts. That leaves a gap across a turn ending, and one shared wave token obscures whether each worker actually stopped. See the proposal and delta specs for scope.

## Goals / Non-Goals

Reuse session-scoped typed messages, checked memory writes, existing tool authority and owned cleanup. Avoid a second history store, new dispatch classes, remote controls or background jobs.

## Decisions

- Record bounded results at settlement. Track open proposals per invocation until the private session write is confirmed. Use the existing atomic session checkpoint and a small progress marker to distinguish a lost reply from an unsent write. Closing outstanding proposals at checked interruption settlement also covers an abandoned caller. Waiting for the next provider request would still discard a completed mutation.
- Continue using mandatory current receipts in original order. Exclude the corresponding just-stored rows from optional history and from a second append. Loading them as optional context alone would allow context fitting to discard required results.
- Give each read an independent cancellation signal beneath the turn signal. Use typed stop evidence from the worker, since a requested cancellation cannot overrule a returned result. Bind the terminal action to the current exact card identity, never a reusable provider call ID.
- Separate uncertain external dispatch from proven cancellation. Preserve tool cleanup and the turn journal's replay fence. Keep private bodies out of outcome reports and preserve the successful JSON contract.

## Risks / Trade-offs

- More frequent private writes could slow large waves. Move existing receipt writes forward and keep state bounded per active batch. Drain all workers before returning an error.
- A late stop can race a completed call. Check exact live identity and derive the terminal state from the returned outcome.
- Output can stall during SIGINT. Keep delivery independent of owned work and bound best-effort reporting after cleanup.

## Operational surface

The terminal adds a local selected-card action alongside existing card controls. The ordinary Run stdout writer and signal cleanup remain in place. Native terminal tests use isolated stores, test providers and owned processes. No listener, new secrets, binary or deployment changes are required.

## Integration contract

Use the connector's prepared-read API for cancellation. Keep session, actor, invocation and provider call IDs distinct. A typed private tool result retains its original call ID. Public event outcome strings add `not_started` and `unknown`. Successful Run JSON and stream envelopes retain their shape. A failed batch can report its public status and per-call outcomes independently of the success object.
