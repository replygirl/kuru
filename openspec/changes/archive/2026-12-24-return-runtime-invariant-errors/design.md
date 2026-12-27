# Design

## Context

A driver owns issued work after a client or actor disconnects. Internal checks that panic while updating the queue, settling receipts or recovering the actor can mask the first failure and repeat side effects.

## Goals / Non-Goals

Stop admitting on uncertain state. Retain existing session, recovery, journal and tool semantics. No public error format, protocol version or configuration change.

## Decisions

- First check selected records and indexes, then change state. Use fallible lookup when an exact value can be absent. When a value is already validated, carry that value through the operation.
- Preserve the ordinary interrupted-turn path. A tool call needs proof of its own admission. A partial settlement cannot authorize another call or advance an unrelated receipt.
- Recover locks only for single replacements or independent fields where each update leaves the state valid. A poisoned compound transition loses authority. Keep approval and ticket responses conservative and surface the error through the owning driver.
- Keep the existing public versus private presentation boundary. Describe the missing operation or recovery step in errors without including arguments or private context.

## Risks / Trade-offs

- [Unsettled work] → Retain ownership through actor cleanup and ledger reconciliation. Dispatch failures must not cut an already-issued effect short.
- [Stalled callers] → Wake observers and close pending review paths on driver failure.
- [Mode drift] → Remove fallible assumptions while retaining exact prompt bytes and existing golden checks.

## Operational surface

The existing terminal and session host use their normal private endpoint, connection limit and owner. No secret, host configuration, service, release or architecture changes. A terminal already has recoverable turn errors. The driver must keep those errors visible while ending access to a damaged session.
