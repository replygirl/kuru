# Verification

## 1. Send-only identity [critical]

- [x] 1.1 @integration (agent) authenticate and send on three loopback endpoints with no socket start, verify exact room and sender -> PASS. The three scheduled_sender loopback scripts required exact getMe, GET users/@me and auth.test identities, no socket launch and a matching chat or topic, Discord room and Slack channel.
- [x] 1.2 @runtime (agent) reject invalid or changed installation, wrong recipient and credential failures before sending -> PASS. The sender scripts refused a changed Discord bot ID, a non-bot identity, a Slack user alias, rejected authentication and a nonlocal fixture. Existing room and installation checks also passed.

## 2. Pending traffic [critical]

- [x] 2.1 @integration (agent) inspect held stop messages and ordinary traffic twice while keeping the oldest update unconfirmed -> PASS. Two offset-zero polls returned the same stop with unrelated traffic omitted. The ordinary receiver still read its original question afterward.
- [x] 2.2 @runtime (agent) distinguish partial and invalid pages from absent socket replay -> PASS. A page of 100 entries or a malformed message blocked a complete status. Valid withdrawals survived a malformed neighbor. Duplicate update IDs failed. Slack and Discord reported no replay.
- [x] 2.3 @regression (agent) check normal foreground event handling, scoped lint, formatting and protocol documentation -> PASS locally on macOS. Ten selected gateway cases, host Clippy for all targets of gateway and app, cargo fmt, git diff and repository metadata passed. Reviewed links in docs/protocols.md. No live credentials, external deliveries, complete suites or platform-specific runs. Those remain separate acceptance work.
