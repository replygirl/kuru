# Proposal

## Why

Project checks now read and authenticate Git metadata on launch, resume
and session selection. Those checked reads can block a terminal's async
worker when filesystem operations are slow.

## What Changes

- Await checked project discovery and revalidation on blocking workers.
  Carry retained directories and the exact selected catalog record through
  each check.
- Review startup, driver selection, backup and session transfer with the
  existing blocking audit. Preserve authority and cleanup boundaries.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The terminal app, runtime and memory package keep their existing user
controls, authentication, storage format and private protocol.

## Surfaces

- [x] interactive — target admission and workspace review
- [ ] deploy
- [x] integration — native file identity and the memory service
- [ ] agent-behavior
