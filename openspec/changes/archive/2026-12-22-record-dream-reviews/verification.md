# Verification

## 1. Read-only completion proof [critical]

- [x] 1.1 @integration (agent) inspect a private record through local and managed owners, including an ordinary checked read-only attachment -> The macOS local owner and a managed writer plus read-only attachment returned identical records and immutable parents. Wrong scope, unrelated named stream, changed base, old selection, another view and a reclaimed ref all refused. The live head and selected status stayed unchanged.
- [x] 1.2 @integration (agent) inspect before completion, after final append, after checked reconciliation and after a later unrelated private write -> Both owners distinguished inherited records, a new report, three consecutive private merges and a later unrelated write. The first managed fixture exposed a detached revision pool that could not resolve a live parent. The corrected lookup uses immutable hashes against the live owner for graph queries and the selected commit for the row. All 21 final memory, protocol and reconciliation tests passed.

## 2. Human-facing evidence [critical]

- [x] 2.1 @runtime (agent) inspect a paused validated dream and inherited, incomplete or missing candidates -> The paused real candidate remained ineligible while its outcome was uncertain. Exact open and conflicting candidates exposed the staged choices. Earlier inherited logs, a copied or malformed report and a missing ref exposed no completed proposal. The live revision and log stayed unchanged before resolution.
- [x] 2.2 @runtime (agent) page through live automatic dreams, legacy reports, stage changes and unsafe failure details -> The macOS runtime displayed one addition, one retirement and an instruction-override refusal, then paged back past a later automatic dream to a legacy report. Projection omitted private tendency text, diagnostics and private notes. The recorded developmental move from zero to one stayed visible after undo, which removed only the undo selection.
- [x] 2.3 @regression (agent) run existing dream, development, reconciliation and protocol tests without recording -> All 47 selected macOS runtime tests passed, including cancellation, independent reconciliation, typed owner-loss recovery, periodic, explicit and shutdown dreams, role coverage, existing hooks and the four built-in mode baselines. All 21 selected memory tests passed, including the unrecorded protocol 2.11 comparison and operation classification.

## 3. Delivery

- [x] 3.1 @regression (agent) run host and Windows-target lint, formatting, docs, strict validation and managed drift -> Host and Windows-target Clippy passed for memory and runtime. Formatting, the public docs build, links and anchors, strict validation and managed-drift checks passed. The native fixtures ran on macOS. Native Linux and Windows and workspace coverage remain for CI.
