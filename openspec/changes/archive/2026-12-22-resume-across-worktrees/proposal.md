# Proposal

## Why

Sessions can now appear in the picker from any confirmed worktree. An exact
resume of one of those sessions needs a fresh launch bound to the target, so
the person can resume from the current terminal without changing other files.

## What Changes

- Resolve an exact resume destination using the current catalog and project.
  Name the tool directory and recheck its identity before admitting the session.
- Capture the target's own configuration and prompt authority under its own
  workspace trust review. Preserve explicit invocation choices without passing
  one-time approvals, local grants or source instructions.
- Stage an interactive switch while the existing session is still held. Keep
  the original session usable after a failure, and carry unsent drafts across
  a successful change without sending them to a model.

## Capabilities

### New Capabilities

### Modified Capabilities

- `session-lifecycle` adds cross-workspace resume with independent authority and a checked terminal handoff.

## Impact

Use the existing project resolver, private handoff and exact driver selection.
Share launch logic across the CLI and TUI, add native fixtures and document
the behavior. No new credential store, process, database or protocol.

## Surfaces

- [x] interactive — session selection, trust and the active composer
- [ ] deploy
- [x] integration — checked Git records, private service and native terminal
- [ ] agent-behavior
