# Verification

## 1. Stream contract [critical]

- [x] 1.1 @runtime (agent) hold selected-speaker progress, add a private reasoning sentinel, then start another turn with the same ID -> The real managed-memory streaming test held a speaker after a 9 KiB multilingual delta and private reasoning. Each observer saw a valid, bounded public tail with the omission flag. A lagging subscriber returned only the first answer while another conversation reused its message ID.
- [x] 1.2 @integration (agent) send, disconnect, subscribe, settle and try missing or terminal task subscriptions -> Dropping and resubscribing returned the current task first, committed the full answer once, and replayed that answer without dispatch. A second conversation returned the same cancellation status as CancelTask. Missing, terminal and unauthenticated requests were refused.

## 2. Delivery [critical]

- [x] 2.1 @e2e (agent) open an authenticated stream against a native Kuru server and signal drain or cancellation -> All 13 native server tests passed on macOS. The part test now compares the persistent speaker in the streaming result with the direct answer after its first assertion incorrectly expected an alias. Both shutdown paths exited with an unread subscription still open. Each emitted one terminal event matching GetTask after restart.
- [x] 2.2 @regression (agent) run related runtime and listener tests, static checks and docs checks -> The scoped runtime suite passed all 34 cases on macOS, then all nine lifetime and server regressions passed after releasing the preview at settlement. All 13 native server tests passed. Locked runtime and app typechecks and Clippy on the host and Windows target passed. Rust formatting and documentation build, links and content passed. Native Linux, Windows and instrumented coverage remain CI work. The fixtures did not use live credentials or remote services.
