# Tasks

## 1. Cover recovered content

- [x] 1.1 Extend `backup.rs` managed fixture with search and exact reopen checks for every searchable project kind on the original, converted and restored projects. Verify the native image and scan the protected files.
- [x] 1.2 In `store/seal/tests.rs` stop a live client without unwinding. Check engine retirement, scan the private store and reopen the same private, note and candidate words.
- [x] 1.3 Compare a single-pass scanner against `test_support/engine_contract.rs`, including overlap and duplicate needles, and retain a dependency only if the workload improves.

## 2. Verify

- [x] 2.1 Run related real-engine migration, correction, revision and cleanup cases, then static and documentation gates. Record observed and unrun evidence separately.

## Evidence

Both expanded cases passed in an unoptimized macOS build against the bundled Dolt engine. Search found the same ranked hits across the remapped plaintext project, its sealed replacement and a verified native backup restored to the original project. The checks reopened every hit at its own revision and compared the owner, session, mode, logical address, kind and wording. They scanned the stopped project files and backup in UTF-8 and UTF-16LE. The separate live-child fixture killed the retained writer after three commits, observed engine retirement, scanned its files and reopened the exact private words, note and open dream by ID.

The managed fixture alone took 32.34 seconds on a warm rerun. A test-only Aho-Corasick comparison including the short scanner check took 33.75 seconds. Nested and duplicate matches and both encodings passed, with no measured wall-time benefit for this workload. The original scanner and dependency set remain unchanged.

With the original scanner restored, 22 focused memory tests passed on macOS. These included all interrupted owner phases, sealed SQLite import and a full-width multilingual label, explicit purge, source-correction and historical revert, the engine scan's positive controls and both expanded cases. The two scoped runtime regressions for exact note forgetting and dream promotion, undo and reopen passed. Host and Windows-target memory Clippy, type checking, formatting, repository metadata, managed Cospec, docs build and local links passed. These fixtures used isolated synthetic keys. Native Windows and Linux execution and the full workspace coverage gate remain CI work. The installed executable and real desktop service are covered separately.
