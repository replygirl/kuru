# Proposal

## Why

Some native paths prove ownership and then look for the handle again with an assertion. Retaining the checked handle through the operation removes the second lookup while preserving the platform guarantees.

## What Changes

- Carry checked child names and retained file identity through native publication and removal.
- Keep process and pending I/O owners attached until completion or conservative cleanup.
- Record the proof behind remaining private invariants and check externally derived indices.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Internal changes to `kuru-platform` and its fixtures. The Rust API, native handle ownership, private object checks, unsafe-code exceptions and timing policies stay unchanged.

## Surfaces

- [ ] interactive — no UI changes
- [ ] deploy — no host policy changes
- [x] integration — preserve checked file, process and Windows IPC semantics
- [ ] agent-behavior — no prompt or dispatch changes
