# Report local operation metrics

## Why

A person debugging a long session can see individual diagnostic records until they rotate. The durable usage ledger tracks inference and costs but cannot answer how often operations failed, were cancelled or retried, or how much time they took.

## What Changes

- Count turns, tool calls, provider requests, actual provider retries and dreams by outcome in one running harness. Sum elapsed milliseconds without reading the diagnostic ring or persisting a second ledger.
- Show the same snapshot through `/metrics [json]` and an opt-in `--metrics text|json` report on standard error at shutdown.
- Publish and test a closed versioned JSON schema. Explain scope, units, overlap and exclusions alongside diagnostics.

## Capabilities

### New Capabilities

### Modified Capabilities

- `operational-diagnostics` covers invocation-scoped operation metrics and their local presentation.

## Impact

Runtime operation settlement, a default no-op native provider retry observation, the terminal command registry and CLI, JSON schema and documentation. Schema validation reuses the existing test dependency. No new store, migration, collector process, timer or export endpoint. The diagnostic ring, ordinary output, provider behavior, usage ledger and permission decisions stay unchanged.

## Surfaces

- [x] interactive — command help, terminal snapshot and optional CLI report
- [ ] deploy
- [x] integration — documented JSON contract for local scripts
- [ ] agent-behavior
