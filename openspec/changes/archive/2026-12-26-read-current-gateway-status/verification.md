# Verification

## 1. Observing a live gateway [critical]

- [x] 1.1 @regression (agent) Have the real receiver change Slack status between the reader's data and identity checks -> A real publication over the open report failed with `regular file was unlinked` on macOS arm64. Moving the predecessor first failed with `file name no longer identifies the held object`, matching Linux job 160913016101. After the fix both cases reported only `Slack · connected`.
- [x] 1.2 @unit (agent) Check further displacement, invalid records, receiver ownership and stopped status -> All three new cases failed on the single read, then passed. A second change stopped at two observations. Invalid JSON, a missing report, a hard link and a displaced receiver lock were rejected. All 24 gateway unit cases passed, including stopped status and ownership.
- [x] 1.3 @e2e (agent) Run the Slack replay terminal case with the real CLI and local gateway endpoints -> The real CLI passed the Slack replay and isolated administration cases on macOS. The replay checked connected status, no additional effect, one recorded turn and its original thread.
- [x] 1.4 @integration (agent) Check formatting and lint the host and Windows application targets -> Formatting and host and Windows x64 application lint passed. The planner selected all three new cases and Slack replay. Native Windows publication under an open report still requires hosted CI.
