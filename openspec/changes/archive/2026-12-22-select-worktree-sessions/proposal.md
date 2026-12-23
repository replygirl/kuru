# Proposal

## Why

The service can share one owner across worktrees. Launch, session selection
and maintenance still use the opened directory as the project. Each active
session also needs a visible, independently checked execution directory.

## What Changes

- Resolve the shared memory path for runtime and CLI operations and native
  maintenance barriers. Name the project and warn before storing on an
  unverified link or purging the shared history.
- Record the actual workspace on every session and fork. Show current,
  moved and unavailable checkouts in the project list and resume picker.
- Restrict continuation to the latest nonremoved session in the opened
  workspace. Refuse an incorrect execution root before private session
  reads, leaving the selected driver intact.

## Capabilities

### New Capabilities

### Modified Capabilities

- `session-lifecycle` binds continuation, labels and tool roots to checked workspaces.
- `project-memory-service` uses one resolved project for launch and administration.

## Impact

Change runtime session admission and listing in `kuru-runtime`, driver
and origin helpers in `kuru-memory` and launch, commands and picker display in
`kuru`. No new protocol or database fields. Dedicated follow-up changes cover
fresh authority when switching checkout and explicit access to old stores.

## Surfaces

- [x] interactive — session picker and command-line selection
- [ ] deploy
- [x] integration — native filesystem, Git metadata and embedded memory
- [ ] agent-behavior
