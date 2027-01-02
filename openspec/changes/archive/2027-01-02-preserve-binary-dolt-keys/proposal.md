# Proposal

## Why

Dolt 2.9.1 treats LEFT and RIGHT on VARBINARY as text operations. An
unrelated non-UTF-8 key can abort the upgrade of a released v1 database
and can break scans that only need to recognize an exact prefix or suffix.

## What Changes

- Compare binary prefixes by byte range and suffixes without decoding unrelated keys. Keep validating selected rows.
- Preserve legacy data and migration receipts. Cover live layout and state reads with unrelated binary entries.
- Keep the usage ledger's range queries and query-plan controls. Test byte-for-byte paging against an independent full scan that accepts all keys.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. Arbitrary bytes are already valid in these storage columns.

## Impact

The changes belong to kuru-memory. The schema, stored data, public API,
runtime policy and deployment are unchanged.

## Surfaces

- [x] interactive — opening an existing project and inspecting or editing its history
- [ ] deploy — infrastructure or release topology
- [x] integration — Dolt text coercion on binary columns
- [ ] agent-behavior — model, prompt or routing policy
