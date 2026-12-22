# Proposal

## Why

Large read-only legacy inventories and exact scope checks can outlast the
thirty-second observation window while SQLite is still returning rows or
advancing a scan. Separately, a command that lost the result of an explicit
candidate abandonment imposes a second deadline and polls the owner even
after it has returned uncertainty. Both cases need a decision grounded in
the observed operation.

## What Changes

- Treat a full interval without SQLite progress as a stall. Preserve inventory
  limits and exact source selection. Require ordinary legacy tables for the two
  scans so a substitute view cannot extend the wait with generated rows.
- Await one checked owner outcome after a lost candidate-abandonment reply.
  Report success only for proven abandonment and preserve the original error
  with any refusal or uncertainty.
- Exercise delayed progress, silence, invalid evidence and real command routes.

## Capabilities

### New Capabilities

### Modified Capabilities

- `legacy-memory-import` observes progress on inventory and selected scope proof.
- `project-memory-service` provides the authoritative outcome of an accepted abandonment to the CLI.

## Impact

Changes `packages/kuru-memory/src/migration.rs`, `apps/kuru-tui/src/cli.rs`,
their tests and memory documentation. The terminal app may need Tokio's
existing test clock feature as a dev dependency. No schema, protocol, command
syntax or credential changes.

## Surfaces

- [x] interactive — command outcomes, diagnostics and elapsed waits
- [ ] deploy — no deployment change
- [x] integration — read-only SQLite input and verified WAL preservation
- [ ] agent-behavior — no prompt, model or tool changes
