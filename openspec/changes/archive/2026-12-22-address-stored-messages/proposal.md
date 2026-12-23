# Proposal

## Why

A newest-tail history loses its place when another session writes. A person inspecting memory needs a durable way to point to one logical record and continue a bounded read across layout and revision changes.

## What Changes

- Give messages an identity made from the retained logical history, record owner and kind, and existing signed sequence.
- Add exact lookup and bidirectional paging on a selected memory view. Check the caller's namespace and optional session separately from the supplied identity.
- Continue each page on the captured commit and allow a named earlier commit of that view, with explicit provenance and typed refusals.
- Serve identical reads through the private project owner and document the read contract and limits.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `versioned-memory` — stable identity, scoped inspection and revision-bound continuation.

## Impact

The privileged kuru-memory facade, versioned store, private service contract and memory documentation change. The private protocol gains typed read operations. Existing rows, actor scope, stored formats and provider input stay intact.

## Surfaces

- [ ] interactive — no terminal or CLI changes
- [ ] deploy — no changes to deployment
- [ ] integration — no third-party API changes
- [ ] agent-behavior — no changes to actor retrieval, prompts or tools
