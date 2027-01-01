# Verification

## 1. Report a real change or preserve the source [critical]

- [x] 1.1 @regression (agent) Send identical and canceling hunks through the file tool -> Before the fix the regression received a successful checkpoint for an unchanged edit. The direct CLI also replaced the file twice and recorded both receipts. After the fix both cases report unchanged, preserve the original file identity and add no checkpoint.
- [x] 1.2 @integration (agent) Use valid hunks and an actor retry with the same receipt, then request selected undo -> The actor test accepted a mixed three-hunk change, returned the same receipt on exact replay and rejected conflicting arguments. Both fresh no-change attempts left one receipt and selected undo restored the exact original bytes.
- [x] 1.3 @e2e (agent) Drive the built CLI against isolated files and inspect the checkpoint list -> With a rebuilt CLI, two unchanged proposals exited with status 1 and a clear correction hint. The valid replacement exited with status 0 and file list showed one applied checkpoint. The 751 ordinary connector tests, five offline harness checks, connector Clippy, formatting, docs and the CLI build passed. Six manual connector tests and the paid mode test were excluded.
