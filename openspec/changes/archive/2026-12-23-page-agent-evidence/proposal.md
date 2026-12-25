# Proposal

## Why

A task list needs a stable view of every matching inbound journal. Sending complete histories, prompts and outputs from the owner just to count matching tasks would make paging expensive and expose unrelated content to the listing path.

## What Changes

- Add one read-only evidence page to a checked main state cut. Keep a session's retained ingress binding and the minimum journal fields needed to establish identity, route and settlement.
- Reuse the owner attachment, project history scope, bounded revision reader, cursor and reply envelope. Advance the private protocol and verify its pin.
- Exercise local and attached reads with multiple pages, concurrent updates and rejected scope and cursor combinations.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `versioned-memory` provides narrow ingress evidence on a pinned revision.

## Impact

Changes the memory facade, store, private operation contract, fixtures and developer guidance. No SQL migration, new storage, listener method, provider action or actor grant is added. The runtime will validate the retained bindings and hydrate selected records separately.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
