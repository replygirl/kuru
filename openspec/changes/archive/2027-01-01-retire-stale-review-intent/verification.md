# Verification

## 1. A change of intent invalidates automatic permission [critical]

- [x] 1.1 @regression (agent) Submit a correction during a pending permission check in a real terminal -> On main the new real PTY test failed with “a stale approval wrote guide.md after correction”. With the fix the identical test twice observed a new prompt, no write after denial and a fresh approved write. Both captured review requests excluded the correction.
- [x] 1.2 @integration (agent) Exercise a correction already present at start and a public question response through the runtime -> Both paths through an_early_correction_or_an_answer_retires_the_original_permission_intent produced a human prompt with zero passes and no file change using an isolated Dolt store.
- [x] 1.3 @integration (agent) Exercise pending and completed checks through the connector, including a worker -> All 13 automatic connector tests passed. In the new worker case a ready allow, deny or uncertain reply each lost to changed input. The worker attempted one pass and its parent attempted zero.

## 2. Ordinary use

- [x] 2.1 @e2e (agent) Exercise the automatic permission terminal tests and turn input behavior -> Six terminal tests passed covering Auto and Explicit across reopen, interruption, the local offer, queued recipient changes and join versus separate submission with retry. The unrelated opt-in model download was skipped here. The connector suite also preserved rule and grant precedence.
- [x] 2.2 @integration (agent) Check documentation and repository quality -> mise run docs:check built the site and passed its generated content, local links and anchors. Formatting and all three affected Clippy tasks passed with warnings denied.
