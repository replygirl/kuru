# Proposal

## Why

The project keeps private worker transcripts, but the initiating part sees only the returned result. The person needs a way to review the underlying work after a session ends and to save one transcript without sharing its neighbors.

## What Changes

- Add a private `/workers` inspection panel for the current session. Link each worker to its part and any parent and show the original brief, ordered exchanges and confirmed outcome.
- Let `kuru sessions workers SESSION` list worker identities and outcomes and `kuru sessions worker-export SESSION WORKER --output PATH` save a single checked private transcript as JSON.
- Keep worker material outside the composer, conversation, public transcript exports and forks. Preserve removed sessions until explicit project purge.
- Verify paging, reopening and retained ownership with managed memory, isolated commands and a native terminal. Document the private output and ordinary export boundary.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `worker-transcripts` adds owner-facing inspection and explicit private export.

## Impact

Memory facade and existing revision cuts, the runtime's active session binding, terminal inspection, command routing, file staging, session fixtures and user documentation. No new schema, wire operation, model capability, remote endpoint or dependency.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
