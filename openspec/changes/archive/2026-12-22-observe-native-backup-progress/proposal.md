# Proposal

## Why

A native backup can advance through copying, validation and hashing for longer than the service currently allows for the entire operation. A large or slow working dataset should remain eligible for publication while every stage progresses. A silent operation still needs bounded failure detection and exact cleanup.

## What Changes

- Renew backup waits only on checked native, SQL, image or metadata progress. Preserve bounded capture and the private staging and publication checks.
- Extend the existing request-scoped service progress exchange to dedicated backup attachments. Withdraw publication authority on peer loss and keep accepted cleanup owned.

## Capabilities

### New Capabilities

### Modified Capabilities
- `project-memory-backup` — Native image progress, silence and cleanup observations.
- `project-memory-service` — Dedicated backup progress, client loss and final publication.

## Impact

Scoped to the memory package's native backup, attached exchange, dedicated SQL validation, tests and memory documentation. Uses existing native process observations and the unreleased private protocol's authenticated progress frames. No new schema, dependency, credential access, background service, backup format, command option or runtime configuration.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — Retained Dolt session and native CLI operation lifecycle
- [ ] agent-behavior
