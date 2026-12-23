# Verification

## 1. Exact settlement [critical]

- [x] 1.1 @runtime (agent) Advance exact and unrelated workers on a controlled clock -> Local macOS. Paused-clock request and response tests followed five advancing writer steps across more than two client silence intervals, then waited for guarded evidence. A later same-key registration, a different view with the same ID and unrelated completions could not prolong a silent worker. Dropped and damaged registrations stayed unknown.
- [x] 1.2 @integration (agent) Exercise disconnect, invalid traffic and concurrent registration -> Local macOS. Managed disconnect and cancellation released the frame allowance, retirement count and waiter while the original write was still active. Paused-clock duplex tests showed a pipelined byte stops a partial progress write immediately. A peer holding both halves open without reading released its own wait after transfer silence, then the original worker settled successfully.
- [x] 1.3 @integration (agent) Exercise actual Dolt receipts, candidates, usage and session selection -> Local macOS. The focused package pass exercised 56 cases. After adding the stalled reply regression, the matching prepared supervisor and 57 selected library tests passed. These covered main and usage early proof, dropped and rejected handlers, concurrent sessions, candidate creation, transitions, reconciliation and abandonment, driver reattachment, and sibling writes across owner restart.

## 2. Integration

- [x] 2.1 @regression (agent) Verify protocol, scoped checks, documentation and Cospec -> Local macOS. All 57 focused tests including the unrecorded protocol pin passed. Host and Windows-target memory lints, package typecheck, formatting, docs build, content and links, managed spec checks and strict validation passed. Native Windows and Linux execution and workspace coverage remain CI work. No live account was used.
