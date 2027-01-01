# Prevent successful edits that leave the source unchanged

## Why

An edit can replace a file and report an applied checkpoint while leaving every byte unchanged. A local CLI probe reproduced this with an identical replacement and with two adjacent hunks whose effects cancel. A caller can then mistake the operation for completed work, and the unnecessary replacement invalidates the earlier file identity.

## What Changes

Reject a fresh file_edit plan whose final byte sequence matches the captured source. Return a correction hint before preparing a checkpoint or publishing a replacement. Preserve valid edits, exact receipt replay, undo and whole-file writes.

## Capabilities

### Modified Capabilities

- `verified-file-edits` — require an actual byte change for a new exact-context edit.

## Impact

The connector's hunk planner and tool description, direct CLI and actor results, tests and user documentation. No changes to grants, file_write, grading, budgets or the checkpoint format.

## Surfaces

- [x] interactive — direct file_edit result
- [ ] deploy
- [ ] integration
- [x] agent-behavior — file_edit outcome and retry guidance
