# Proposal

## Why

A slow checkout or validation read can consume almost the whole write
allowance. A later SQL statement can then be interrupted even as a valid
receipt-bearing write keeps advancing. A client waiting for that work
can lose the reply before it learns the result.

## What Changes

- Renew SQL silence checks at successful checkout, statement, row and
  return boundaries. Retain explicit deadlines for unchanging probes
  and the typed acquisition diagnostics.
- Cover ordinary, catalog, usage, candidate and post-open pool work.
  Preserve the pending receipt, reconciliation and writer ownership rules.
- Extend request-scoped progress to SQL-backed service dispatch and
  its owned write workers. Correlate and coalesce advances as for history.
- Require the new private protocol minor before admitting a request.

## Capabilities

### New Capabilities

### Modified Capabilities

- `versioned-memory` observes statement progress while preserving checked pool acquisition, return and uncertain writes.
- `project-memory-owner` accepts correlated progress for SQL-backed requests.

## Impact

Changes pool, server, store and typed RPC internals in
`packages/kuru-memory`, plus their tests and the memory guides.
The private protocol moves from 1.14 to 1.15 on this branch. Existing
sessions finish on their own owner. Deployment depends on the coordinated
major change for clients that echoed an owner's newer advertised version.
No schema change, new dependency, CLI option or persistent state.

## Surfaces

- [ ] interactive — existing failure and uncertainty diagnostics
- [x] deploy — private owner compatibility and checked startup
- [x] integration — SQLx pool, Dolt and the authenticated local protocol
- [ ] agent-behavior — no change to prompts or provider dispatch
