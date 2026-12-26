# Verification

## 1. Interrupted admission and proof [critical]

- [x] 1.1 @regression (agent) Poison real control, tool receipt and progress locks during runtime operations -> Before the correction an operation panics. Afterwards admission fails closed, receipt state stays uncertain and valid snapshots retire.
- [x] 1.2 @unit (agent) Exercise missing tool admissions, interrupted input and malformed selection state -> Return an error without consuming unrelated state.
- [x] 1.3 @runtime (agent) Drive ordinary and interrupted turns, batch reconciliation and actor restoration -> Existing state, cleanup and recovery checks pass.

## 2. Runtime compatibility

- [x] 2.1 @equivalence (agent) Check retained mode behavior, prompts and tool results -> Exact existing fixtures pass.
- [x] 2.2 @integration (agent) Check static package, documentation and repository gates -> Formatting, lint, typecheck and Cospec checks pass.
- [x] 2.3 @e2e (agent) Drive a recoverable turn error through a real terminal -> A completed frame shows the failure and the terminal accepts input afterward.
- [x] 2.4 @eval (agent) Observe actor and tool fixtures with interrupted work -> No duplicate launch, hidden peer content or change in the chosen policy.

## Regression evidence

The prepared macOS runtime suite on 2026-12-24 reproduced seven failures in `poisoned_` cases before the corrections. The driver admission, active queue and fresh inbox, aborted-turn drop guard, tool receipt and progress reader all panicked after the injected interruption. The card reader recovered a window containing stale previews. Deliberately interrupted mutexes belong only to the test and use a caught panic to set the standard poison flag.

The run that exposed the poisoned locks passed five direct state checks for catalog management, malformed exercise advance, relationship publication, composed membership and sibling admission with wrong receipts. These results do not establish a pass on the unmodified parent. The independently reproduced authored-mode mail failure has its own record.

## Interrupted-state behavior

The same focused runtime command used for outside delivery passed all sixteen checks in 28.27 seconds on Apple silicon macOS on 2026-12-24. The seven previously failing cases now pass. An interrupted client schedule drops the old authority and cancels its active turn, an interrupted inbox refuses additional input and receipt access fails without consuming a neighboring admission. Whole-value progress and aborted-turn slots still retire correctly. The card projection drops its incomplete bounded preview while retaining subscribers.

## Runtime source review

- Selection validates contributed senders against the immutable draft map before use. Active identities, retained owners and part locations use checked selection. Effects use positions returned from the same final part vector. Reversion checks the current position and exact before-image before mutation. Queue positions and card IDs come from the same retained queue, with no intervening removal.
- Parent report indices are assigned as each report row is appended. Optional context cuts record note and summary lengths before each append. Fitting starts only with a nonempty list and performs a bounded binary search over those positions. A worker takes the starting length, appends the proposal and sibling results, checks the complete byte budget, then saves exactly the appended proposal. Parallel read positions are assigned from the current wave length before pushing that member.
- Projection cuts preserve complete UTF-8 characters. Outside delivery uses the fixed first sixteen bytes of a SHA-256 result. Tool continuation pages validate text offsets and wire limits. Cursor checks now precede exercise access. The caller's turn relationship proof remains available after a malformed request.
- Acknowledging a summary changes its accepted flag only after the existing storage proof. Reconciliation visits unconfirmed entries. A failed event delivery cannot authorize another write. Trace rows, retry instants, elapsed counters and diagnostic deduplication entries contain independent values and never authorize work. Admission state, byte reservations and partially settled receipts use the conservative error path.

## Runtime compatibility checks

A broader single-threaded run of the same prepared test executable failed while polling the wording fixture on the default debug stack. That fixture has its own scoped correction. The remaining 88 selected cases ran separately in 469.70 seconds. Eighty-seven passed and the worker-only process entry point was ignored as designed. The checks covered interrupted and committed tool batches, lost replies, actor death and recovery, worker ownership, delivery redaction, session admission, control and input state, both directions of card delivery, continuation references, retained mode behavior, prompt fingerprints and exercise transitions. They used only isolated local stores and fixture providers.

The wording fixture passed in 7.50 seconds on the default stack after the independent setup and reopen lifetime change in `c0fb537a`. The scoped panic-lint invocation was `mise exec -- cargo clippy --no-deps -p kuru-core -p kuru-runtime --lib --all-features --locked -- -D warnings -D clippy::unwrap_used -D clippy::expect_used -D clippy::panic -D clippy::unreachable -D clippy::todo -D clippy::unimplemented`. It passed along with ordinary all-target Clippy for both packages. An initial invocation without `--no-deps` found the expected independent platform sites still due for their own audit. The full policy will need all packages before workspace activation.

`mise run format:code`, `mise run //apps/kuru-docs:format:check ::: //apps/kuru-docs:lint ::: //apps/kuru-docs:build` and both built delivery validators for the repository and generated documentation passed on macOS.

The second single-worker pass repeated both Clippy invocations and completed `mise exec -- cargo check -p kuru-core -p kuru-runtime --all-targets --all-features --locked` and all 272 core tests with unchanged goldens. Its separate final memory fixture reproduced a historical comparison panic in `carry-verified-store-state`, outside the runtime targets. `mise run cospec -- validate return-runtime-invariant-errors --strict` passed without warnings.

`mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test --locked --all-features -p kuru --test terminal -- real_pty_actor_recovery queue_returns_unsent_drafts_and_withdraws_commands_on_cancel_and_failure --test-threads=1` passed both macOS Arm64 PTYs in 16.89 seconds. The 80-column completed frame showed the worker loss and one replacement, kept the private draft out of view and accepted the next answer at 120 columns. The queue fixture verified draft restoration and withdrawal through cancellation and failure.
