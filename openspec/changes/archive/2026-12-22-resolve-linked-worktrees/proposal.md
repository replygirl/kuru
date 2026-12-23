# Proposal

## Why

Linked Git worktrees of one repository need a stable project memory identity.
A checkout can contain a forged or stale link, so its own claim is insufficient
to choose a different project's private storage.

## What Changes

- Resolve checked forward and reverse Git records without requiring a Git executable.
- Keep the exact opened workspace separate from the repository's corresponding memory path.
- Capture enough directory identity to relocate a moved checkout and refuse a replacement.
- Return an explicit reason when link verification requires an independent project.

## Capabilities

### New Capabilities

### Modified Capabilities

- `project-memory-service` gains a checked project resolution boundary for linked worktrees.

## Impact

Add a Rust API and tests in `packages/kuru-memory`. This stage resolves
identity without opening stores or activating configuration. The following
service and session changes will adopt it together. No database, protocol,
dependency, CLI or grant changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — Git worktree metadata
- [ ] agent-behavior
