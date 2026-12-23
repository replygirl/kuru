# Verification

## 1. Indexed access [critical]

- [x] 1.1 @benchmark (agent) count unbounded plans on a seeded embedded database before and after -> Seeded 256 sessions, 1,024 public turns and 1,024 messages. Full-table reads fell from three to zero and the four ordered history cases lost their TopN sorts. The final catalog sort is over the bounded range including ties.
- [x] 1.2 @regression (agent) drop the relevant secondary index in the isolated fixture -> Dropping the lifecycle index caused the next-order and page-boundary assertions to refuse. Dropping the message index made the history assertion refuse.
- [x] 1.3 @equivalence (agent) run the session, transcript and usage ledger tests and exercise tied order and removed sessions -> Walked all pages of active, removed and combined sessions with ties and 11-row pages. Checked the newest session, removed high-water mark, invalid state and revision pin. The shared usage plan test passed. The targeted suite passed 56 checks, with two unrelated opt-in lifecycle measurements ignored.

## 2. Quality

- [x] 2.1 @integration (agent) run target lints, formatting and strict validation -> Formatting, host and Windows target Clippy and strict validation passed.
- [~] 2.2 @runtime (agent) exercise plans on native platforms -> defer: the embedded engine passed locally on macOS. Additional native platforms run on the PR.
