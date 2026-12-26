# Proposal

## Why

Runtime dispatch still assumes that interrupted tool, input and session records can always be read. A poisoned lock or stale actor selection can unwind the driver again during recovery, lose visible errors and make a completed effect look retryable.

## What Changes

Return errors or withhold authority when state is uncertain. Preserve owned cleanup and recovery evidence. Recover individually replaceable values only where every intermediate value is valid. Carry validated values across dispatch, selection and restore without indexing unchecked external input. Keep prompts, budgets and ordinary mode behavior stable.

## Capabilities

### New Capabilities

### Modified Capabilities

- `session-control` — report uncertain driver state and withhold new work until checked recovery

## Impact

The runtime owns session control, actor restoration, input queues, tool receipts and their tests. The change keeps durable schemas and external transports intact. General lint enforcement across crates follows the implementation audit.

## Surfaces

- [x] interactive — existing turn and control error paths
- [ ] deploy — no deployment change
- [ ] integration — no new endpoints
- [x] agent-behavior — interrupted tool and actor admission
