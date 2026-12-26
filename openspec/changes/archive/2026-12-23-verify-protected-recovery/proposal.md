# Proposal

## Why

An isolated smoke check can miss content present only on retained branches or referenced by a later digest. A real owner should still find the same records after plaintext history is converted, backed up and restored. Its files must remain free of recognizable protected text when interrupted during live work.

## What Changes

- In `backup.rs` use the managed backup fixture's existing timeline, episode, digest, classified note, session and public history evidence with tool data and a current summary. Compare search and exact reopen across conversion and restoration.
- In `store/seal/tests.rs` interrupt a real sealed store holding private, note and pending dream content. Wait for the owned supervisor to reap the engine before scanning the entire private project and checking recovery.
- Measure the existing file scanner against a single-pass matcher before taking a new test dependency. Preserve the original scanner if the comparison shows no benefit.

## Impact

This adds behavioral coverage of `sealed-project-memory`, `memory-search`, `versioned-memory` and `project-memory-backup`. The two expanded fixtures took 72.45 seconds in one unoptimized local run. No dependency changes were retained. All credentials are synthetic. No schema, protocol, CLI or installed behavior changes are planned.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — real bundled engine, supervised process loss and native restore
- [ ] agent-behavior
