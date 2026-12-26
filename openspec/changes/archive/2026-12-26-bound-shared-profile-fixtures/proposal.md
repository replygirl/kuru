# Proposal

## Why

The real shared-profile test overflows the Windows runner stack during the runtime suite. This aborts the process before it can verify the other privacy and recovery cases.

## What Changes

Split fixture phases so opening two projects and checking proposal decisions do not keep their large temporaries in one nested poll path. Retain both simultaneous projects, real consent, profile isolation, deadlines and teardown.

## Capabilities

### Modified Capabilities

## Impact

Shared-profile runtime tests only. Production code, test thread sizes, scheduling and permissions remain unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
