# Proposal

## Why

A command can wait almost a full interval to win election, then lose the
rest of that same interval waiting for a retiring owner. An authenticated
memory request or reply can also exhaust one interval during a large
transfer even though both endpoints are still moving bytes.

## What Changes

- Give election, owner acquisition and accepted maintenance retirement
  separate inactivity checks. Repeated probes and unverified activity do
  not extend the wait or confer authority.
- Continue large authenticated transfers while bytes move within the
  existing frame and memory limits. Keep the compact private handshake
  bounded by complete proofs, preserving replacement of cancelled calls.
- Document the observable conditions and verify slow successes, genuine
  stalls, forged or incomplete frames and held native locks.

## Capabilities

### New Capabilities

### Modified Capabilities

- `project-memory-owner` observes verified changes of ownership phase and authenticated transport progress.

## Impact

Changes the waits in `packages/kuru-memory/src/service.rs` and
`service/rpc.rs`, their fixtures and the memory guides. Distinguishes
open-time measurement backstops from starter departure in the unshipped
delivery harness comments and contributor documentation. No new option,
service, wire message, schema change, protocol floor or dependency.

## Surfaces

- [ ] interactive — no new command or interface
- [x] deploy — private project service and its existing launcher
- [x] integration — private IPC frames and checked native authority
- [ ] agent-behavior — no prompt, model or tool changes
