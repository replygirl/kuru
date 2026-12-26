# Proposal

## Why

An isolated Windows mise installation passed its conversation and checked project purge, then fixture teardown failed on an OS sharing violation. The temporary root was still held when its first deletion ran.

## What Changes

- In `packages/kuru-delivery/tests/support/mise_acceptance.rs`, retry only a transient Windows sharing violation after successful purge. Verify the same directory before another attempt and report a retained path on failure.
- Exercise transient and persistent holds with real Windows handles in the `windows_mise` integration target.

## Impact

Only Windows test cleanup changes. Installation, process ownership, purge verification and failure evidence remain intact. The success path has no delay.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
