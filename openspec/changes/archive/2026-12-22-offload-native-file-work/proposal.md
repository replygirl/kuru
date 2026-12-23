# Proposal

## Why

Serial file tools currently run on the executor polling the turn. A slow filesystem operation, authentication read or diagnostic ring write can hold up unrelated peers and the next terminal frame. Contributors need a check that catches regressions in these paths and keeps exceptional work visible.

## What Changes

- Audit the shipped async paths in the app, runtime, connectors, memory and platform crates.
- Give serial native file operations an owned blocking worker and retain settlement through cancellation and cleanup. Preserve the existing permission, checkpoint and ordering contracts.
- Isolate diagnostic disk writes and hot credential reads while preserving checked ownership and publication order.
- Check direct blocking calls on host and Windows source in ordinary lint and tooling. Require a local explanation at each retained statement and document the coverage limits.

## Capabilities

### New Capabilities

### Modified Capabilities

- `parallel-tool-execution` covers owned serial file work and its cancellation boundary.
- `operational-diagnostics` covers bounded background ring writes and final drain.
- `repository-delivery` covers the blocking-call check and audit.

## Impact

Changes touch the app, runtime, connectors, memory and platform sources, delivery tooling and package tasks, root task aggregation and contributor docs. The tooling may need direct pins on the existing Rust syntax parser crates. No new limits on operations, change to which tools can overlap, credentials migration or protocol changes are planned.

## Surfaces

- [x] interactive — terminal responsiveness during a held operation
- [ ] deploy — no deployment topology change
- [ ] integration — no external contract change
- [x] agent-behavior — serial tool execution and cancellation
