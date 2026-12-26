# Proposal

## Why

The store already proves cursor bounds, resolves exact SQL receipts and validates branch identities. Repeating unchecked lookups later in a transaction or after settlement hides these facts and obscures which values can be used if a thread was interrupted.

## What Changes

- Carry checked values into history and state pages, export counts, continuation insertion and schema migrations.
- Distinguish complete pending-operation and cache replacements from incomplete updates. Preserve the original SQL connection identity and receipt until successful reconciliation.
- Attach a local reason to any remaining assertion about a private infallible owner. Inspect slices fed from rows or files.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The scope is `packages/kuru-memory/src/store.rs`, its store modules and fixtures. Keep migrations and their exact digests, sealed and plain formats, rollback and compensation, pagination, bounded reads, session settlement, candidate decisions and usage validation unchanged. No new public API, schema, wire, dependency or deployment change.

## Surfaces

- [ ] interactive — no new commands or displays
- [ ] deploy — no lifecycle change
- [ ] integration — existing database and private protocol contracts
- [ ] agent-behavior — no model or prompt change
