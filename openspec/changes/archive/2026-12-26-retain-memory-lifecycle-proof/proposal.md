# Proposal

## Why

An opening owner transfers several retained handles between the supervisor, pool, service and session driver. The code sometimes reconstructs ownership with an unchecked lookup after already establishing it. A cleanup path must preserve the same exact child and file through retirement, including during unwinding.

## What Changes

- Carry ownership proof through memory startup, lock release, backup and stage activation. Replace assertions about handles with existing checked error paths or retain a local reason when an owning type guarantees the value and its trait is infallible.
- Keep handoff, driver and receipt paths conservative across interruption. Reuse the existing retained-state, rejection and uncertainty paths.
- Account for the lifecycle's input indices and synchronous mutexes, including poisoned locks, in the source review.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only the memory package and its fixtures change. Existing session selection, request and receipt wire shapes, progress and silence semantics, lifecycle lock duration, exact child ownership, SQL transaction cleanup, branch outcomes and on-disk state must be identical. No dependency, public command, protocol pin or migration changes.

## Surfaces

- [ ] interactive — no presentation change
- [ ] deploy — unchanged owner placement and activation policy
- [ ] integration — no change to SQLx, the Dolt bundle or private service contracts
- [ ] agent-behavior — no prompt or routing change
