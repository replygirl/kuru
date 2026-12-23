# Proposal

## Why

A session list can fail because another instance appended a turn while the runtime was reading labels and counts. Exports and fork browsing can lose their next page for the same reason. The picker also hides the words at a boundary and creates indistinguishable forks.

## What Changes

- Capture the catalog, public pages and runtime metadata at one existing immutable read cut for each traversal.
- Let long validated public predecessor walks and forks finish while they are making progress.
- Open the shared picker from bare `/resume`, show readable labels and public boundary text, and let people name forks. Keep exact resume and the existing sessions command.

## Capabilities

### Modified Capabilities

- `session-lifecycle` gains repeatable traversals, fork progress and one naming and resume experience.
- `project-memory-service` extends the existing read handle and private protocol to cover these operations.

## Impact

Memory SQL, private IPC and compatibility fixture, runtime session projection, terminal and CLI commands, user guides and native coverage. No schema migration, provider change or additional dependency.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
