# Verification

## 1. Saving an off request [critical]

- [x] 1.1 @regression (agent) refuse the first audience notice after a paired owner requests off all in a new room -> On `44d9036f5` the new binary fixture failed with `live stop was acknowledged without ending the plan`. After the fix the same owner and group left no plan or session, the binding remained undisclosed and the rejected notice was the only attempted send.
- [x] 1.2 @e2e (agent) accept that notice and then invoke the original wake-up key after each outcome -> With the same Telegram fixture accepting the notice, Kuru disclosed the audience first, then confirmed the withdrawal. Invoking the original job key after each outcome produced zero provider calls and zero further sends.
- [x] 1.3 @integration (agent) run ordinary disclosure, busy approval and cold stop fixtures -> Six selected cases in `mise exec -- cargo test --locked -p kuru --all-features --test terminal` passed on macOS with one test thread. They exercise the new first stop, a held off reply, a cold wake-up, ordinary disclosure and unpaired traffic, a restarting tool review and rejected voice input during review.

## 2. Operational guidance

- [x] 2.1 @manual (agent) compare the guides with account selection, receiver locking and stored sender startup -> Inspected `runner.rs` and `runner/trigger.rs`. The foreground command claims the profile before selecting a single piped token or all saved credentials. A wake-up requires an idle receiver. The scheduling and protocol guides explain the single-account limit, including while disconnected, and show how to check status and run the saved accounts together.
- [x] 2.2 @integration (agent) run the public docs checks, host lint and formatting -> `mise run docs:check` passed formatting, lint, the VitePress build and the public link and anchor checks. `mise exec -- cargo clippy --locked -p kuru --all-features --test terminal --lib --bins -- -D warnings`, `mise run format:rust`, `mise run cospec:managed:check` and `git diff --check` passed.

The binary tests used loopback Telegram, synthetic tokens and an isolated scheduler fixture. Real messages and native scheduler registration were outside this check. The checks covered the affected macOS paths. Cross-platform and instrumented coverage runs remain in CI.
