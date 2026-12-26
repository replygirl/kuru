# Verification

## 1. Visible interruption identity [critical]

- [x] 1.1 @regression (agent) Cancel an active provider request in a real isolated PTY and finish a second prompt -> Before the fix the completed 120×35 frame showed one marker after the cancelled request and another after the next prompt. The same fixture now shows the cancelled prompt, one stop, the next prompt and its answer in order.
- [x] 1.2 @integration (agent) Refresh stored turns, reuse an answer and reopen the session -> The full-screen PTY kept that order and one marker during stored-result reuse and after reopening. Reuse made no provider request. Focused transcript fixtures kept two separately interrupted turns distinct alongside an identically named speaker quoting the marker. Refreshing a pending interruption preserved its display identity and the completed retry retained the answer immediately after the marker.
- [x] 1.3 @e2e (agent) Check incremental plain presentation around a replacement and a following answer -> The plain terminal fixture cancelled a held local request, completed the next one and counted one interruption in the entire output through that answer. The separate dumb-terminal fixture still preserved a draft without repeating summaries, tool outcomes or replies.

## 2. Supporting checks

- [x] 2.1 @runtime (agent) Run scoped terminal tests, formatting, lint and managed checks -> On macOS, 46 display and transcript tests, six adjacent runtime tests and six real PTY fixtures passed serially. These covered the cancellation race, stale completions, detachment, stored speaker labels, draft retention and exact retry. The `//apps/kuru-tui:lint`, `format:code` and `cospec:managed:check` mise tasks passed. Fixtures used isolated stores, synthetic credentials and local providers. Native Windows and workspace coverage remain CI checks outside this focused host run.
