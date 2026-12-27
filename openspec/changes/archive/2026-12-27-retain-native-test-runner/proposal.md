# Proposal

## Why

Two Windows partitions each started all 455 app unit tests after a test
profile setting landed on the other side of Cargo's subcommand from its
runner configuration. Both reached the outer job limit.

## What Changes

- Keep Cargo's runner and build settings together in the native partition
  helper under `packages/kuru-delivery/src/coverage`.
- Exercise the invocation with real Cargo and a disposable test crate.
- Record the command contract in `docs/development.md`.

## Impact

Only the existing native test jobs use this helper. Preserve the inventory,
coverage thresholds, deadlines, workflow topology and credentials.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
