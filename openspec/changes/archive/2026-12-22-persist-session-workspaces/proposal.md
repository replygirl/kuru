# Proposal

## Why

A shared project will hold sessions from multiple Git worktrees. Durable
identity must keep the directory where a session began even if its worktree
moves, disappears or is replaced before the next invocation.

## What Changes

- Add checked creation and fork operations that save the caller's workspace
  identity beside the new session, preserving the source's own identity.
- Preserve old rows without inventing a checkout. Validate the catalog format
  and include the origin in driver comparisons, exports and backup history.
- BREAKING for old private memory clients. Advance the owner contract to 2.6
  and migrate the live project catalog to schema 11.

## Capabilities

### New Capabilities

### Modified Capabilities

- `session-lifecycle` gains durable workspace identity for project-bound creation and forks.

## Impact

Change `kuru-memory` storage, migrations, the private RPC and checked facade,
catalog fixtures including TUI tests and the memory documentation. Earlier
revisions remain readable. Project sharing and tool activation stay in the
following application change. No new dependency, prompt or permission.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — Dolt schema and private memory owner contract
- [ ] agent-behavior
