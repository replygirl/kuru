# Verification

## 1. Checked profile selection [critical]

- [x] 1.1 @integration (agent) discover bounded user and repository Markdown, reject unsafe inputs and check trust -> All 150 kuru-core checks passed including bounded discovery, project precedence, rejected control characters and over-limit content, plus trust digest fixtures. The real CLI test profile_requires_review_before_project_dispatch_and_preserves_inspection passed with an isolated project and demo provider.
- [x] 1.2 @equivalence (agent) compare ordinary provider requests and built-in baselines -> The unchanged seed digest and policy fixtures passed in kuru-core. The runtime recorded exact former shared prefix bytes, including each mode’s unchanged peer instructions after the prefix, across requests to every built-in part.
- [x] 1.3 @integration (agent) change profile, resume, start a fresh session and try a forbidden effect -> The fake provider received the new register only after selection. The checked project default reached both /new and a separate fork, resume retained each session choice, and a requested file write stayed denied and absent on disk.
- [x] 1.4 @integration (agent) remove or change the selected source and reject failed saves -> A rejected name and a dropped write response produced no premature change. The checked receipt published the chosen profile on reconciliation. A later launch with a changed source withheld provider calls until reset. Malformed control events and fake actors were withheld.

## 2. Guided exercise control [critical]

- [x] 2.1 @unit (agent) round-trip declarations, invalid syntax and bounds -> kuru-core passed the four empty built-in lists, serde round trips and rule-specific refusals for invalid starts, jumps, instruction and count bounds, names and scope.
- [x] 2.2 @runtime (agent) run repeat, optional skip and return across a resume and profile change -> Eight focused runtime checks passed on macOS with real Dolt. The test mode visited a repeated first step, skipped an optional step, returned and completed after six turns. Resume and profile changes kept its cursor and exact retries did no provider work. A separate three-turn cap ended despite provider text. A mode switch recorded its own reason. Forking withheld consent, and stale declarations and unreachable saved cursors blocked further dispatch while permitting exit.
- [x] 2.3 @runtime (agent) exit while idle and during provider work -> Idle exit cleared the active row in the native fixture. The pending provider observed all outstanding work dropped on typed cancellation. Typed exit and a reopened store retained the reached step, interrupted prompt, note and speaking focus.
- [x] 2.4 @eval (agent) run the deterministic sensitive-prompt evaluations -> All five deterministic TUI safety cases passed with the default profile, covering dependency, disclosure persistence, distress, sycophancy and the review boundary. The optional live reviewer requires interactive opt-in and was excluded.

## 3. Terminal controls [critical]

- [x] 3.1 @e2e (agent) inspect macOS PTY frames at 80 and 120 columns and send raw Ctrl+Q and the exit command -> A macOS PTY with a real private store and test-only mode passed. Inspected 80×24 and 120×36 frames showed Profile brief plus Exercise sample, the step and Ctrl+Q or /exercise exit. The command exited while idle. Byte 0x11 cleared an active provider draft and restored the composer without revealing either instruction body.
- [x] 3.2 @integration (agent) send exit through busy and overlay states -> The shortcut took priority over a mode picker and active transcript selection, kept the draft intact and left the queue empty. Rendered sizes from 12×1 through 120×38 retained an exit hint, with the entire 64-character profile name visible at 80 columns. Busy starts were refused and the busy exit command accepted.
- [~] 3.3 @e2e (agent) exercise native Linux and Windows terminals -> defer: This host is macOS. Linux PTY and Windows Console execution of the shared fixture require their native CI runners.

## 4. Repository checks

- [x] 4.1 @regression (agent) run scoped Rust checks, Windows-target lint, format and tooling -> Core, runtime and app host lint and typecheck passed, along with runtime and app Windows-target lint, format:check and lint:tooling. The app library passed 300 plus its source guard on rerun after using the full cleanup path. All 15 ordinary visual checks passed. The final 20 focused app and runtime checks passed together. No live provider or duplicate coverage run.
- [x] 4.2 @integration (agent) verify docs, strict specifications and managed files -> mise run docs:check built VitePress and verified public artifacts, local links and anchors. Strict Cospec validation and managed checks passed before and during implementation.
