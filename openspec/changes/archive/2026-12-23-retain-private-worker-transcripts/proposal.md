# Proposal

## Why

A bounded worker needs a private record of what it was told and what it did. The person who started a session should be able to review that work later without inserting its transcript into any part's context or the session's public history.

## What Changes

- Keep a separately addressed transcript per delegated invocation in the project store. Attribute it to the originating session, turn, part and any immediate parent worker.
- Store ordered private entries and an explicit outcome through normal checked memory checkpoints. Bound every write and distinguish unfinished work from completed work.
- Let a human-facing caller list records and read a selected transcript against one revision. Maintain the separation between private owner access, public session export, session removal and explicit project purge.

## Capabilities

### New Capabilities

- `worker-transcripts` defines private storage, identity, bounded inspection and lifecycle of a delegated worker's record.

### Modified Capabilities

None.

## Impact

Kuru memory facade, managed Dolt fixtures and memory documentation. Reuse existing project scopes, message rows, checkpoints, state cuts and read pages. No new database, table, service operation, mode activation, worker execution or tool grant. The runtime and terminal consume this contract in the subsequent delegation changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
