# Verification

## 1. Integrated actor path [critical]

- [x] 1.1 @equivalence (agent) Run existing grants, bounded receipts, actor recovery and session tests without changing expectations -> 32 focused runtime tests passed with all named/anonymous policy, actor recovery, batch, bounded result and closing guards selected. Two TUI unit tests and seven native terminal tests passed, including worktree launch, driver retention, actor loss, batch cancellation and exit handoff. The PTY driver runs its ignored helper as a child. The separate CLI binary selected no tests for these filters on macOS.
- [x] 1.2 @eval (agent) Capture a continuation after named, anonymous and withheld consultations -> The named, anonymized and withdrawn turns of bounded_consultation_follows_the_current_visibility_rule passed on embedded Dolt. Each captured continuation had one tool receipt within 8,192 escaped bytes and no extra peer message.
- [x] 1.3 @integration (agent) Check managed memory, published layout and private protocol fixture -> Six focused memory tests passed on macOS, including both physical layout migration and refusal cases, managed fork after a lost reply, backup and restore, read-only session behavior and the unmodified private protocol 2.7 pin.
- [x] 1.4 @regression (agent) Ask for a retained peer page while attribution or text is withheld, then lift the rule -> retained_consultation_requires_current_access_without_repeating_the_request reproduced disclosure of the omitted sentinel on the second turn before the fix. It passed afterward. Both withdrawals returned unavailable, then paging recovered the marker with exactly one original peer request.

## 2. Static checks

- [x] 2.1 @regression (agent) Run scoped lint, typechecks, workspace format, repository and documentation checks -> Memory, runtime and TUI host and Windows-target lint, typechecks, workspace formatting, repository checks, managed artifacts and documentation build, content and links all passed. Strict Cospec validation exited successfully with legacy length information only. Other native platforms and combined coverage remain CI work. No live account used.
