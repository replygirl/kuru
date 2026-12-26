# Proposal

## Why

Newly admitted public turns carry a time. Their tests no longer exercise the stored, undated pending rows that still need to accept corrections and settle. The new checks also accepted any nonempty timestamp.

## What Changes

- Seed pending undated and channel rows in a real temporary Dolt store and send them through retry, addition and settlement.
- Bound a fresh turn's timestamp by the Unix milliseconds observed around admission.

## Impact

Only the checkpoint tests in `packages/kuru-memory/src/store.rs`. No format, schema, time source or admission policy changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
