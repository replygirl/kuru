# Verification

## 1. Placement and attribution [critical]

- [x] 1.1 @integration (agent) Valid and invalid mode declarations, named access, version changes and unchanged built-in behavior. -> All 169 kuru-core tests passed, including declaration validation, relationship principal binding and version coverage. Seven managed runtime baseline and parent evaluations passed, including all four built-in mode memory and isolation checks.
- [x] 1.2 @integration (agent) Checked real-Dolt rows survive reopen, show originating project and writer, reject scope misuse and settle uncertain writes in the owning service. -> The focused memory suite passed 12 tests with managed Dolt on macOS. personal_actor_store_is_disjoint_and_rechecks_selection preserved the project revision across private and shared writes and denied foreign, revoked and oversized access. checked_personal_owner_survives_lost_reply_restart_and_other_writers recovered the exact original receipt and checked writer and project on the retained revision.

## 2. Disclosure and effect boundaries [critical]

- [x] 2.1 @eval (agent) Captured actor prompts and tool outcomes distinguish selected from unrelated identities across different projects and disabled sessions. -> two_projects_require_independent_personal_choices_and_a_live_recipient passed against real Dolt on macOS. Captured calls distinguished personal owner, named reader, unrelated peer and unselected or disabled projects. The headless harness respected independent stored choices, third-party ingress withheld personal rows and active mixed dreams were refused before a candidate could publish.
- [x] 2.2 @runtime (agent) A live revocation, changed target or denied retry blocks transmission, and ingress or unapproved access cannot write. -> The two-project fixture stopped a continuation and a scoped write on revoked permission and endpoint replacement. Three native connector tests passed against controlled HTTP peers, including revoked_context_cannot_cross_the_retry_boundary with zero sends after initial refusal and exactly one send before withdrawal during a rejected request.

## 3. Compatibility and documentation

- [x] 3.1 @regression (agent) Exercise scoped native regressions and run static, managed, format, repository and documentation checks. -> On macOS the final managed runs passed 12 memory and 28 runtime cases. Switching the project off during an actor request stopped its next personal write and continuation. Core, connector, memory and runtime host lint and type checks passed. Connector, memory and runtime Windows-target lint passed. Formatting, repository metadata, managed Cospec drift, docs build, content and links passed. Native Windows and Linux behavior, full workspace coverage and release checks remain CI work. Real-account tests remain deferred by the maintainer.
