# Proposal

## Why

The Linux broker checks only the source and destination names of a rename, so it can move a protected entry inside an ordinary directory. It also creates files with its own mask, can stall unrelated descendants during a connection and can lose access to the procfs records of a reparented child.

## What Changes

Check only the directory being moved, refusing an unproved or protected subtree. Respect the requester's creation mask. Keep the broker responsive during Internet connections, and keep orphaned children under its ancestry while their shell runs.

## Capabilities

### New Capabilities

### Modified Capabilities

- `shell-confinement` adds missing Linux cases for subtree moves, caller umask, reparenting and concurrent socket progress.

## Impact

Restricted Linux dispatch in `kuru-platform`, its process fixtures and the shell profile guides. The existing shell-confinement requirements still apply. No policy, dependency or configuration changes.

## Surfaces

- [ ] interactive — CLI or TUI changes
- [ ] deploy — deployment or workflow topology
- [ ] integration — external contracts
- [x] agent-behavior — restricted shell operations
