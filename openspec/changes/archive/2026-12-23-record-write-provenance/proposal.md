# Proposal

## Why

Current history names each mutation and its durable operation ID. It cannot say which mode, prompt version or actor supplied a write. A later revision cannot reliably supply those facts after a lost reply or a candidate promotion.

## What Changes

- Introduce validated, bounded metadata on a cloned writable memory view. Support a default writer for its writes and exact per-key exceptions for mixed state batches.
- Carry session, optional turn, mode generation and writer evidence through the checked private protocol. Bind it to the existing receipt and Dolt commit in the same transaction.
- Keep the normal list bounded. Add read-only lookup of one reachable revision and optional retained membership for verified wording.
- Preserve earlier rows, raw notes, label and operation IDs. Separate missing information from identifiable storage work. Test managed sessions, recovery, candidates and restore.
- Keep runtime attachment and user-facing inspection as separate changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `versioned-memory` binds an immutable writer to each covered mutation and permits exact history inspection.
- `project-memory-service` carries and verifies attribution with its matching receipt.

## Impact

Changes shared mode metadata validation, memory storage, RPC, history records, tests and operating documentation. Advances the private protocol pin without a SQL migration or new dependency.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
