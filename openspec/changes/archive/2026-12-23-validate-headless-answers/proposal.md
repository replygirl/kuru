# Proposal

## Why

A headless caller cannot tell from a successful turn whether a tool consuming its answer can use it. Checking stream text externally can misjudge a complete answer because this projection is deliberately capped and redacted.

## What Changes

- Accept an optional JSON Schema from a bounded local file with explicit Run and reject bad inputs before configuration.
- Ask the speaking part for conforming JSON and allow up to two corrections before settlement, charging ordinary budgets.
- Report a separate verdict in machine output, withhold mismatches in text mode and use exit 4 for a settled mismatch. Preserve failure and interruption precedence.
- Bind retries to schema content and describe the contract in the command and exit reference.

## Capabilities

### Modified Capabilities

- `headless-run-stream` — checked answers, stable retries, exact exit status and bounded terminal records.

## Impact

Touches CLI input and delivery, the runtime speaking loop and turn journal, the existing Responses connector, validator dependency scope, native tests and documentation. No new service method or database migration. Runs without a schema retain their existing behavior and output.

## Surfaces

- [x] interactive — Run flags, errors and help
- [ ] deploy
- [x] integration — Responses output schema and request fixtures
- [x] agent-behavior — speaking instructions and bounded correction requests
