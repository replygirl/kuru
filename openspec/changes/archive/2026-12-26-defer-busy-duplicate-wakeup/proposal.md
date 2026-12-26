# Proposal

## Why

A scheduled wake-up can race a live gateway while it records a delivery. The restart test saw the duplicate exit with an access lock error even though an existing receiver already owned the work.

## What Changes

- Test real service contention before inspecting a scheduled job. Preserve registration, profile and due-time checks under the same exclusive service lease.
- Exercise overlap under both native locks, cold admission and the original uncertain-delivery restart.

## Capabilities

### Modified Capabilities

## Impact

Local gateway admission, its private store and scheduled command tests in apps/kuru-tui. The command, schedule and receipt formats are unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
