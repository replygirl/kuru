# Proposal

## Why

A comparison can show a changed belief without identifying the exact turn or standalone operation that wrote it. A person who wants an earlier version of one part's notes also needs a way to restore selected rows without silently reviving forgotten material or losing later work.

## What Changes

- Trace a selected note to its introduction and subsequent wording at a checked revision. Trace a compaction record through its separate summary provenance. Distinguish a stored operation without a turn from an unknown origin.
- Add a read-only preview and an explicit compensating change for one part's project notes. Select each forgotten restoration and each later forget individually. Permit the person to exclude any wording changes.
- Recheck the main head, part, historical addresses and choices under the existing owner and receipt discipline. Expose the resulting revision and retained-history outcomes through the CLI without starting a provider.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `versioned-memory` specifies historical origin evidence and checked scope.
- `durable-notes-inspection` specifies selective, previewed compensating changes.

## Impact

Changes the memory store, typed private service and contract pin, runtime operator boundary, native CLI, docs and real-engine fixtures. Reuses existing message identities, revision evidence, storage and actor reads. No schema, provider, prompt or tool changes. Interactive browsing and additional record kinds follow separately.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
