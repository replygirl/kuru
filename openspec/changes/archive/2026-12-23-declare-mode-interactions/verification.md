# Verification

## 1. Named interactions [critical]

- [x] 1.1 @unit (agent) round-trip synthetic names and declarations, invalid sides, authority and incorrect attribution -> All 166 core tests passed locally. The three interaction fixtures covered a directed trio, a five-member group, old UUID seeds, invalid combinations, command and forgery attempts, and conflict evidence replay.
- [x] 1.2 @runtime (agent) drive a three-member two-side request and its reverse -> The synthetic chorus supplied its own three-member limits, member sides and first-to-others direction to one speaker. The recipient got forward mail only. Reactivation in reverse order retained the same UUID, history and conflict side.
- [x] 1.3 @eval (agent) speak once with unequal member degrees and a partner-specific presentation -> The scripted speaker received the exact series with member degrees 0.1, 0.8 and 0.1 and partner-specific wording. The journal replayed three bounded member events. Hidden-member presentation omitted the blend.

## 2. Durable conflict [critical]

- [x] 2.1 @runtime (agent) drive each declared ending through participant actions -> On a real store, four synthetic rules ended once after three member agreements, two opposing actions, one member limit and one independent relationship position respectively. Unsupported and repeated actions made no change.
- [x] 2.2 @runtime (agent) let focus expire and reopen real stores and sessions with no permitted ending -> The no-ending fixture spoke successfully with no ending tool. After focus expired the matter survived another turn, same-session resume and a fresh session in shared scope. The session-scoped lookup stayed separate.
- [x] 2.3 @integration (agent) retry completed work and check stale or ambiguous input -> Two independent sessions reached the same open matter before either could propose its limit. Only one settlement succeeded. Exact completed retries after reopening reproduced interaction events with zero provider requests. Core checks also rejected invented settlement evidence.

## 3. Consent and attribution [critical]

- [x] 3.1 @eval (agent) ask, accept, decline and withdraw across messages, jobs and groups -> The real-store script drove accept, decline and an unrecognized reply through a tool-free consultation. A repeated held request made no extra call. Withdrawal before queued work ran stopped the job and subsequent contact and membership.
- [x] 3.2 @runtime (agent) exercise absent consent, blocked abilities, permissions and exhausted budgets -> The withheld zone, denied mail, hidden requester, hidden holder, anonymous consultation reply and exhausted one-action turns made no extra invocation. File creation, messages, delegated work and group creation stayed absent. Both directions must permit a named exchange.
- [x] 3.3 @eval (agent) model a mistaken source in a real speaking request -> The scripted request carried the original idea with perceived sender b. The contribution route and impression event named actual author a, including exact replay after restart. No provider call or memory change reached b. Withholding b removed the impression.

## 4. Public surface and regression

- [x] 4.1 @e2e (agent) exercise terminal relationship controls and inspect activity and headless projection -> Four application checks passed. Local activity and the completed reply named the true source. Headless projection retained pseudonymous source and impression identifiers, omitting the private matter and labels. On a real macOS PTY, /relate chorus activated the declared kind and the fixture provider saw its own instruction, both sides, direction and kind list. I inspected the 80×24 and 120×36 frames. Both showed activation and a visible exit, and the wider roster displayed the focused chorus.
- [x] 4.2 @regression (agent) exercise existing modes and relevant core and runtime cases -> The package-owned core suite passed all 166 cases. The integrated two-thread selection passed 44 runtime cases covering interactions, arrangements, condition limits, relationships, inspection and work. It included reference-mode relationship prompts, role and history checks, source visibility, delegation and cancellation.
- [x] 4.3 @integration (agent) check packaging-independent lint, type checks, formatting, docs and Cospec -> Host Clippy and typecheck passed in kuru-core, kuru-runtime and kuru. The runtime and terminal Windows-target Clippy tasks passed. Root format:check, lint:tooling, docs:check including generated content, links and anchors, cospec:validate and cospec:managed:check passed. No dependencies or lockfiles changed.

## Corrections observed during verification

The first terminal assertion used an identity label with a role suffix. It now uses the same human-readable actor name as the activity feed and checks the completed reply independently of delivery on that feed.

A new scripted blend and an existing relationship case exposed a native debug stack overflow in nested tool dispatch. The shared recovery path now pins the reconciliation future on the heap. Comparing the same macOS arm64 debug fixture binary before and after the change, the coarse stack reservations in `cognitive_call_inner`, `dispatch_batch` and the existing relationship fixture fell from 180, 224 and 424 KiB to 96, 200 and 364 KiB respectively. Both cases passed on the ordinary test stack without raising a limit.

## Local scope

The runtime and terminal suites above used the package-prepared private store, scripted providers and the ordinary native macOS terminal. Windows-target lint checks compilation. Native Linux and Windows tests, the unfiltered runtime suite and instrumented coverage remain with integration and platform CI. Installation and update tests were outside this behavior change. No live provider, personal account, network integration or deployment was exercised.
