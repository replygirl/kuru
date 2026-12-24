# Verification

## 1. Independent activation [critical]

- [x] 1.1 @e2e (agent) run the built CLI against multiple scopes and committed WAL rows -> The built CLI returned all six scopes, one ambiguous-source refusal, one suppression, one active and one unresolved target and two imports. Two unassigned rows remained explicit. Both new targets reopened with matching revision, message and state. The prior revision, shared content-addressed snapshot, original database and WAL were preserved.
- [x] 1.2 @integration (agent) exercise cancellation during a real import followed by a second pass -> A retained signal was delivered during the first of two real imports. It settled, the second stayed absent, and a new pass admitted only the second. Both stores were active afterward with one shared snapshot and identical database and WAL bytes.
- [x] 1.3 @regression (agent) supply an invalid or over-bound source and conflicting selection -> The CLI rejected combined selection with exit 2 and an over-bound name with only a typed name_limit result. Neither activated memory. An absent source returned null without creating data.

## 2. Configuration and compatibility [critical]

- [x] 2.1 @integration (agent) supply invalid automatic workspace authority and exercise the managed memory layer -> All 111 core checks passed. The dedicated test kept the user timeout and managed default, failed a conflicting constraint and bypassed invalid workspace files. The real CLI imported from the same mixed source with invalid automatic configuration and instructions.
- [x] 2.2 @regression (agent) verify old moved-project import and inventory, docs, lint, formatting and strict validation -> Thirteen focused library and CLI tests passed, including existing moved, automatic, export and purge behavior. Formatting, host core and CLI lint, Windows-target CLI lint, docs build, link and content checks and strict validation passed.
- [~] 2.3 @runtime (agent) run native fixtures on supported hosts -> defer: macOS real-engine fixtures passed locally. Linux and Windows run in native PR checks.
