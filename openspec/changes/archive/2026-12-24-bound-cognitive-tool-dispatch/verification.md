# Verification

## 1. Tool dispatch [critical]

- [x] 1.1 @regression (agent) Stream a state report through the real terminal with the standard Tokio runtime -> Passed real_pty_activity_line_tracks_a_streaming_tool_call on macOS with the normal Tokio stack and the same command path as the failed Linux and macOS jobs. Native PR reruns remain separate. The ordinary debug dispatcher now reserves about 196 KiB in place of 728 KiB.
- [x] 1.2 @integration (agent) Run the state-report and tool-dispatch checks -> Four runtime checks, nine application checks and the wording adoption and reopen test passed on macOS. The host Clippy tasks for both packages passed. No new task or worker stack override was introduced.
- [x] 1.3 @e2e (agent) Confirm the streaming and settled frames in the real PTY -> The real terminal check observed the pending tool, the public response without private arguments and the ready state. The command, retry, checkpoint, compaction, session and picker checks also passed.
