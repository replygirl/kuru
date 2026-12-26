# Proposal

## Why

An access or receiver lock can remain busy between consecutive calls when a concurrent child inherits a transient duplicate. The fixture reproduced a refused successor after the gateway service owner ended while a duplicate descriptor remained open.

## What Changes

Use the explicit record lock through the full gateway operation. Verify each file against its directory while the owner remains held, including scheduled enrolment and dispatch. Keep the same fail-closed contention behavior.

## Capabilities

### Modified Capabilities

## Impact

Gateway local records in the CLI and tests only. The platform lock guard is provided with the earlier permission-store correction. No protocol, settings or time budgets change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
