# Proposal

## Why

A worktree and its main checkout have distinct execution roots. They need one
storage owner and the same maintenance barrier even when the selected directory
exists on only one branch.

## What Changes

- Verify each requesting workspace against its resolved project when publishing,
  attaching, selecting a session and recovering a driver.
- Key endpoint authority, native session locks, backup provenance and restore
  admission by the resolved memory path. Retain the caller's own workspace.
- Start independent owners in a checked existing directory so a detached owner
  can outlive a deleted worktree and a missing projected suffix.

## Capabilities

### New Capabilities

### Modified Capabilities

- `project-memory-service` gains shared worktree ownership, checked driver binding and stable project path provenance.

## Impact

Change the memory service, driver, lease, backup and restore paths in
`kuru-memory` with real Git and bundled Dolt fixtures. Reuse the current wire
contract and storage layout. This service stage precedes CLI selection, UI
activation and explicit administration of earlier separate stores.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — native Git metadata, managed Dolt and local IPC
- [ ] agent-behavior
