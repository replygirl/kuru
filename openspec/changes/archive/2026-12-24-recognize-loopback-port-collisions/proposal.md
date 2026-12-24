# Proposal

## Why

A fresh CLI session failed on Ubuntu when a different listener took the selected loopback port before Dolt bound it. Its diagnostic named both the host and the port. The supervisor recognized only the bare port form and returned an error despite having two unused attempts.

## What Changes

Recognize both exact diagnostics for the chosen 127.0.0.1 endpoint after an owned premature exit. Keep the complete log requirement, single deadline, three-attempt budget, endpoint retirement, and ownership checks intact.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only the private startup diagnostic check and fixtures in `packages/kuru-memory`. The existing versioned-memory requirement for bounded recovery already covers this case.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — exact startup diagnostics of the bundled Dolt engine
- [ ] agent-behavior
