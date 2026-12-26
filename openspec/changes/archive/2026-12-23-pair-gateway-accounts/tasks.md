# Tasks

## 1. Account and conversation policy

- [x] 1.1 Define typed installation and conversation coordinates and a bounded invitation flow. Check ignored, expired, malformed, unrelated and repeated traffic in package tests.
- [x] 1.2 Implement explicit local pairing and group controls, and verify direct reviewer selection, separate own-account status, removal and stale authority in tests.
- [x] 1.3 Gate dispatch on an acknowledged notice and exact binding. Exercise fresh session allocation, local audience review and cross-account, thread and room isolation in tests.
- [x] 1.4 Verify the checked private record codec rejects unknown versions, excess bytes, invalid records and duplicate authority, preserving valid bindings on a simulated restart.
- [x] 1.5 Bind each authenticated delivery to its original session binding before dispatch. Check replay, rebinding, restart, staleness and capacity without retaining any wording.
- [x] 1.6 Verify delayed invitation traffic and messages in the same second as pairing, group activation or manual redirection cannot open a session.

## 2. Platform payloads

- [x] 2.1 Exercise actual event shapes for Telegram, Discord and Slack, including unrelated groups, foreign teams, retries, media and synthetic senders, through one conformance suite.
- [x] 2.2 Generate bounded platform payloads and test same-room routing, Unicode, long text, thread IDs, response validation and mention suppression.

## 3. Package checks and documentation

- [x] 3.1 Register the workspace member, native inventories, coverage, async checks and package tasks. Verify task discovery, affected delivery tests, lint, format and lockfile consistency.
- [x] 3.2 Document the access boundary and observed verification. Check the docs build, links and private Cospec evidence.
