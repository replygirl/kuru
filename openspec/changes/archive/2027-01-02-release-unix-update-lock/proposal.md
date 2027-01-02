# Proposal

## Why

After an interrupted Unix update, immediate recovery can report a busy installation even after the transaction owner has returned. An inherited copy of the lock descriptor can keep the advisory lock alive until the last copy closes. The [Ubuntu recovery failure](https://github.com/replygirl/kuru/actions/runs/53343207285/job/165201034644) reported this symptom.

## What Changes

- Wrap the acquired Unix update lock in the existing delivery lock guard before verifying its identity, so dropping the owner explicitly unlocks the file.
- Verify genuine contention and immediate reacquisition while a duplicate descriptor remains open.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Touches `packages/kuru-delivery/src/unix_update.rs` and the private module condition in `packages/kuru-delivery/src/lib.rs`. Preserves the existing Unix recovery contract, lock file identity, receipt format and busy response. No API, dependency or command changes.

## Surfaces

- [ ] interactive — same commands and diagnostics
- [ ] deploy — unchanged runtime and CI topology
- [x] integration — native Unix advisory file lock lifetime
- [ ] agent-behavior — no inference changes
