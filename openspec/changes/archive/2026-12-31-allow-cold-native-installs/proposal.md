# Proposal

## Why

The latest macOS installation job consumed more than 55 of 60 minutes and a recent Windows job needed 41 of 45 minutes. Removing the seven-minute macOS lint step still places that build above the release job's 45-minute ceiling, even before adding CPU inference dependencies.

## What Changes

- In `.github/workflows/native-tests.yml`, allow 60 minutes for macOS and Windows installations, plus the existing 15 minutes for macOS CI lint and cleanup. Keep Linux at 45.
- Update the corresponding workflow contract in `packages/kuru-delivery/tests/release_workflow.rs` and record timings in `docs/development.md`.

## Impact

This changes only the cancellation deadline of the existing installation job. It adds no work, required checks, permissions, secrets or release steps.

## Surfaces

- [ ] interactive — unchanged
- [x] deploy — native CI and release installation job time allowance
- [ ] integration — unchanged
- [ ] agent-behavior — unchanged
