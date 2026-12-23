# Verification

## 1. Filter dispatch [critical]

- [x] 1.1 @regression (agent) select long Rust identifiers through the actual Git-tree selector and stub package task -> The Git tree fixture failed on the old single command for 127 long names. With batching it captured the exact ordered names at both 127 and 151, each command within 6,144 filter bytes. One 6,145-byte identifier selected the owner.
- [x] 1.2 @integration (agent) exercise a failing later invocation and sets with no runnable matches -> The recorder returned 27 during the second batch. The helper propagated 27 without further invocations. Zero matches throughout produced one full-owner retry after the final batch.
- [x] 1.3 @regression (agent) replay the affected connector diff, run delivery tests, lint and docs -> Replayed the #320 connector changes from 5c8792f4 to 84e40173 with an argument recorder. The exact 127 names arrived in two sets of 95 and 32 (6,135 and 1,965 bytes). All 506 runnable delivery checks passed with two ignored. Format, host Clippy, tooling and docs passed.
- [~] 1.4 @runtime (agent) exercise the revised selector in the affected PR on Windows -> defer: Native evidence needs a push including the updated helper and the connector diff. Check the Windows leg of the refreshed stack.
