# Verification

## 1. Live receiver recovery [critical]

- [x] 1.1 @regression (agent) Fail two Discord resume attempts and send advancing resumes without an addressed message -> Before the fix a heartbeat acknowledged sequence 4 yet the inbox had no progress. Now it reports one recovery for two notifications, then the actual expiry.
- [x] 1.2 @integration (agent) Replay a full inbox before recovery -> Heartbeats continued while all eight slots were occupied. A temporary 503 on the last private-room check retained the stop request. The receiver returned all messages in order before recovery. A stale resume and addressed replay followed by expiry produced no recovery.
- [x] 1.3 @e2e (agent) Make a registered Discord plan due during a reported outage -> The original CLI timed out after 120 seconds with no receipt. The fixed CLI sent one HTTP answer to the original room without a new prompt. The matching session receipt was charged and delivered once even with a duplicate resume. An initial fixture lacking its local registration correctly recorded a blocked workspace.

## 2. Adjacent behavior

- [x] 2.1 @runtime (agent) Check Telegram backlog and Slack recovery -> On macOS all 27 selected gateway tests and six CLI fixtures passed with isolated stores and synthetic loopback accounts. They covered Discord and Slack replay, two held Telegram stops and a charged unconfirmed delivery across restart. Slack closes a failed stream and creates fresh readiness on the next authenticated connection.
- [x] 2.2 @integration (agent) Check host lint, formatting and guides -> All-feature, all-target Clippy with warnings denied passed for both affected packages. Code formatting, Cospec managed-file checks, Git whitespace checks and the docs build, content, link and anchor checks passed. No live accounts or external delivery. Native Windows, full-suite and coverage checks remain for integration CI.
