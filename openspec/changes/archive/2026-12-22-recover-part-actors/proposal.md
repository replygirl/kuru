# Recover part actors

## Why

A dead worker stays in the active roster and cannot acknowledge cleanup. Later requests lose that identity until restart, and a single-turn load test cannot show that two busy sessions keep their own capacity after interruptions.

## What Changes

- Replace a crashed or stalled part or relationship worker for the same identity and private namespace, up to a stated lifetime count. Never resend the interrupted work.
- Let cleanup prove termination when a worker cannot acknowledge a drain.
- Report loss, recovery and exhaustion through typed, projected events and show them in interactive and headless operation.
- Prove the per-session parallel limit under sustained concurrent turns using the bundled database engine.

## Capabilities

### New Capabilities

### Modified Capabilities

- `peer-cognition` covers bounded recovery, cleanup, isolation and sustained session concurrency.
- `headless-run-stream` covers public lifecycle notices and the corresponding terminal presentation.

## Impact

Runtime actor dispatch, events and tests, connector idle detection, terminal and Run status presentation, and operator docs. No data migration, configuration, new dependency, provider route, aggregate session limit or changes to fixed completion and drain totals.

## Surfaces

- [x] interactive — terminal and Run status
- [ ] deploy
- [ ] integration
- [x] agent-behavior — preserve identity, request ownership and private history through recovery
