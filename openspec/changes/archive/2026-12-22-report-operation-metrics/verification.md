# Verification

## 1. Counted work [critical]

- [x] 1.1 @integration (agent) Script turns, tools, provider requests and dreaming -> 14 focused macOS runtime checks passed. The embedded-store loopback fixture asserted 14 populated outcome pairs and eight ledger admissions, with unchanged replay, denied write, failure and cancellation behavior. Additional checks covered session switches, dropped replies, a shell effect of unknown outcome, fitting, compaction, rejected proposals and periodic and exit dreams.
- [x] 1.2 @integration (agent) Exercise native retries through a local HTTP fixture -> 11 sends comprised eight logical admissions and three extra sends (one success, one error, one interrupted). Four focused connector tests passed, including exhaustion at three sends and zero retries after cancellation during backoff.
- [x] 1.3 @unit (agent) Advance a controlled clock -> the paused-clock runtime test observed two overlapping turns summing to 68 ms, one interrupted 49 ms dream, no pending rows, an independent empty collector and saturation at the maximum integer.
- [x] 1.4 @integration (agent) Force diagnostic rotation -> the app test replaced slot zero with the fifth record, checked an identical snapshot after rotation and saw two turns after further work.

## 2. Local reports [critical]

- [x] 2.1 @integration (agent) Compare text and JSON and validate against the published schema -> app tests matched every displayed number and label against the snapshot and validated the CLI report and empty report. Invalid versions, extra fields, disallowed labels and invalid totals were rejected. Markers for prompts, paths, errors, tool data and IDs remained absent.
- [x] 2.2 @e2e (agent) Exercise machine output and failure -> both CLI checks passed. The CLI kept the debug-ring notice separate, returned byte-identical JSON on default and closed-stderr replay and kept exit 2 with a rejected stream terminal and no new admission on mismatched input. Explicit dreaming produced its normal JSON answer plus a text report.
- [x] 2.3 @e2e (agent) Drive the terminal command in a native PTY -> the first run exposed a split JSON field, and the 40-column check exposed wrapped table rows. After using indented terminal JSON and a compact table, the real macOS PTY passed at 80, 40 and 120 columns, accepted the next turn, showed its updated count and restored the terminal.
- [x] 2.4 @regression (agent) Verify package and documentation checks -> the connector, runtime and app typechecks and host and Windows-target Clippy checks passed. The final app rerun passed all five focused library tests, both CLI checks and the PTY. Formatting, docs build, content, links, cospec managed checks and git diff checks passed. The locally built site contained the exact tested schema. Native Linux and Windows behavior and workspace coverage remain CI work. No live provider, credentials or release deployment was used.
