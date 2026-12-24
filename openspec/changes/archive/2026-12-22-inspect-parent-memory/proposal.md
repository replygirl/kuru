# Proposal

## Why

People working below a project need to see which directories hold memory
and where a session should stop looking. A checkout can have a different
physical location from the project that owns its history.

## What Changes

- Add `kuru memory parents` and `/parents` for read-only inspection of
  existing parent stores. Name each directory and explain unavailable ones.
- Accept `stop` and `allow` on either command for the current directory.
  Keep this choice in private user state and apply the main checkout's
  choice to linked worktrees.
- Verify the admission, inspection and cleanup paths before introducing
  actor reads and destination confirmation in a subsequent change.

## Capabilities

### New Capabilities

- `parent-memory` defines discovery, stopping and read-only inspection.

### Modified Capabilities

## Impact

`kuru-memory` owns directory choices and checked inspection. The runtime
retains the admitted project and the terminal app exposes the controls.
Update command and memory documentation, real Git fixtures, embedded
Dolt checks and native terminal tests. No service protocol, database
migration or change to actor inputs.

## Surfaces

- [x] interactive — CLI and terminal inspection and choices
- [ ] deploy
- [x] integration — checked filesystem, Git identity and embedded Dolt
- [ ] agent-behavior
