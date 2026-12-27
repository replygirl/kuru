# Tasks

## 1. Wait for disclosure settlement

- [x] 1.1 Use the existing bounded poll acknowledgement in `apps/kuru-tui/tests/support/gateway_session/attached.rs` before binding. Repeat `gateway_with_terminal_reviews_only_at_the_appointed_account_and_replays_once` to verify audience review, the appointed account's approval, draft retention and replay without a second effect.

The focused terminal test passed five consecutive times on macOS with the loopback bot, native terminals and prepared Dolt. Package formatting and `git diff --check` passed. The original Linux failure still needs a native CI rerun.
