# Verification

## 1. Binary compatibility [critical]

- [x] 1.1 @regression (agent) Run the released v1 migration fixture before and after the SQL changes -> the released-v1 upgrade test passed with unrelated binary data, a high byte inside the mode-key range, different case and a trailing space. Original rows, history, migration receipts and the ready marker survived read-only and writable reopening.
- [x] 1.2 @equivalence (agent) Exercise usage paging and its query-plan controls -> the old and hex-prefix queries agreed on text keys. The scan, stored byte set and range matched at 128, 129, 256 and 257 keys, and for a 260-key session. The four count checks returned 260, 1, 0 and 0. Primary key plan checks and the original negative controls passed.

## 2. Current stores

- [x] 2.1 @integration (agent) Exercise mode inventories and transfers in a real project with unrelated binary rows -> all 15 focused macOS Arm64 cases passed. They include both transfer cases, live inventory changes with an unrelated binary namespace, orphan refusal, dropped transaction rollback and both topology upgrades.
- [x] 2.2 @e2e (agent) Recheck memory and application behavior using the embedded Dolt engine -> the full memory run passed 1,047 tests with six ignored, and all 29 selected runtime callers passed. The CLI and terminal targets passed all 147 and 245 enabled tests respectively. Native and Windows x64 Clippy passed for both memory and the application.

## Reproduction

[Ubuntu package checks](https://github.com/replygirl/kuru/actions/runs/53261945979/job/164942809169)
failed the v1 upgrade with a key containing FE and the usage paging
comparison on FF FF. In isolated VARBINARY tables, Dolt 2.3.5 replaced
invalid bytes during LEFT or RIGHT. Dolt 2.9.1 raised an incorrect-string
error. A binary cast gave the same error. Binary range, literal binary
suffix and hex comparisons worked on both engines.

The first targeted rerun passed the original migration but exposed the
same text conversion in the old COUNT(*) comparison. The test now checks
both legacy queries on text data and compares the binary range to the
independent scan on mixed data. The range SQL in production is unchanged.
