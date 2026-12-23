# Proposal

## Why

The bundled engine's version check, pools and shutdown diagnostics still have elapsed-time ceilings even as they return data or release retained resources. A stalled probe, abandoned connection or stuck reader must still be detected, and only the owner can justify stopping Dolt.

## What Changes

- Observe bounded version output, pipe completion and retained process exit while checking every cold or configured engine.
- Observe each pool's remaining connections independently during shutdown, recovery and candidate retirement.
- Observe real native cleanup and log-reader steps while preserving exact child, server and lifecycle proofs.

## Capabilities

### New Capabilities

### Modified Capabilities

- `embedded-runtime` measures a version probe's silence on bounded observations.
- `memory-store-lifecycle` measures shutdown stalls separately for each owner and pool.

## Impact

Changes the engine, provisioning, pool, server and store paths in kuru-memory, their local fixtures and contributor documentation. The pinned Dolt runtime and SQLx driver remain unchanged. No database, application configuration or public protocol migration is needed.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
