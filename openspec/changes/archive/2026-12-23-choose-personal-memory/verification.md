# Verification

## 1. Project consent and recipients [critical]

- [x] 1.1 @integration (agent) Shared worktrees, independent child choice, preserved parent controls, exact identity, stale and damaged records. -> All 11 focused memory tests passed on macOS. A legacy stop-only record had no answer. A linked checkout changed the answer and the main checkout saw it. The child stayed unanswered, then off. Stale enablement created no store. A changed physical identity and malformed choice failed closed. The independent stop flag survived both changes.
- [x] 1.2 @integration (agent) A checked session admits only the reviewed destination, withholds unknown and changed recipients, rejects stale grants and keeps headless sessions read only for this decision. -> The macOS runtime visibility fixture rejected a foreign data root and all three switch mutations on a noninteractive session. Personal storage stayed absent while parent rows remained accessible. The terminal fixture refused a stale linked-worktree update and a changed sign-in before approving a fresh review.

## 2. Terminal interaction [critical]

- [x] 2.1 @integration (agent) Render the choice and answer at practical widths. Preserve the composer, explicit account review and command busy policy. -> Eleven TUI checks passed, including the registry, busy-command policy, private approvals, status, and 80×24 and 120×35 frame assertions for Profile, the visible recipient, first-use actions and ↵ send. At 40×15 and after resize, no complete-recipient permission was available. Debug output omitted the account.
- [x] 2.2 @e2e (agent) Run headless first, then real interactive launch, answer, restart and worktree change with the compiled executable. -> All ten selected macOS PTY fixtures passed with local account services. A headless prompt containing /personal on left personal storage absent. The question appeared on the next interactive launch. One enablement covered the named account. The next launch and linked worktree both showed on without asking again. A linked refusal won against a stale terminal, an unreviewed new account stayed withheld and an explicit review approved it. The commands sent no provider prompts.

## 3. Compatibility and guidance

- [x] 3.1 @regression (agent) Run focused regressions and the relevant static, repository and documentation checks. -> 33 focused macOS checks passed across storage, runtime, TUI and real terminal fixtures. Host and Windows target lint, type checks, managed Cospec and repository checks passed. After fixing the commands table format, format and public docs checks passed including local links and anchors. Native Windows, Linux and workspace coverage remain for CI.
