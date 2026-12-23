# Proposal

## Why

A linked checkout can already have memory from before worktrees shared their
project. Moving that content into the current project would join independent
histories. Users need a way to find and preserve that earlier store.

## What Changes

- Announce an existing separate store once when launching a session in the
  verified worktree. Keep session work entirely on the shared project.
- Add `--separate-store DIRECTORY` to memory and session inspection commands.
  Support status, history, session listing, session and project export, native
  backup and a separately confirmed purge.
- Bind maintenance to the checked earlier scope. Refuse to create, upgrade,
  merge, resume or write conversation data into the separate store.

## Capabilities

### New Capabilities

### Modified Capabilities

- `versioned-memory` adds explicit historical inspection and separate purge.
- `project-memory-backup` covers capture of a named separate store.

## Impact

Touch project resolution, validated opens and the backup path in
`kuru-memory`, and CLI selection, notices and native fixtures in `kuru`.
Document access and recovery. No new dependency, database format or service
protocol.

## Surfaces

- [x] interactive — CLI commands and first-use notice
- [ ] deploy
- [x] integration — embedded Dolt and native checkout identity
- [ ] agent-behavior
