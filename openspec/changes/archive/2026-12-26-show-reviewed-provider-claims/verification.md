# Verification

## 1. Review before trusting a connection [critical]

- [x] 1.1 @regression (agent) Run the real CLI's trust status on a synthetic project supplying a Chat Completions credential variable before and after the correction -> On the same isolated project the old binary showed only project instructions in `trust status`. The rebuilt binary also showed `provider connection: chat-completions provider connection`, with its project source. The displayed digest now covers the complete set. The endpoint path, synthetic variable and fake key were absent.
- [x] 1.2 @e2e (agent) Exercise status, offline diagnostics, persisted approval and model lookup against isolated HTTP peers -> The real CLI fixture passed on macOS. Both `trust status` and `trust approve --yes` showed the expected redacted category. The two loopback servers remained idle during review and diagnostics. Only the approved connection received the subsequent request, and later connection edits required review again. Native Windows and Linux runs remain with CI. No live credentials used.
