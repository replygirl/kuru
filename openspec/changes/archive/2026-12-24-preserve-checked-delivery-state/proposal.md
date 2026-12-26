# Proposal

## Why

Archive and delivery code asserts values that earlier validation or ownership has already proved. Passing those values directly removes potential process aborts and lets existing errors preserve cleanup and recovery.

## What Changes

- Carry checked mode, file and handoff values through archive creation and application installation.
- Keep subprocess captures owned through observation, failure and cleanup.
- Validate maintainer tool inputs using the existing coverage and release error paths. Keep a reason beside each retained fixed invariant.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Internal to `kuru-archive`, `kuru-delivery` and their fixtures. Release bytes, compatibility, archive checks, install ownership, terminal messages, subprocess cleanup, coverage calculation and thresholds stay unchanged.

## Surfaces

- [ ] interactive — no new options or rendered output
- [ ] deploy — no changes to workflow jobs or release credentials
- [x] integration — archive records, tools and staged-install checks
- [ ] agent-behavior — no prompt or dispatch changes
