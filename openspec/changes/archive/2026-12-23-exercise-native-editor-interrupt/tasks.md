# Tasks

## 1. Check the foreground editor interruption

- [x] 1.1 Configure the isolated console baseline and opt the test editor into native signal delivery in `kuru-platform/src/windows/console.rs`.
- [x] 1.2 In `apps/kuru-tui/tests/fixtures/windows_terminal.rs` register and bound the Ctrl+C observation before publishing ready. In `tests/windows_terminal.rs` send a committed key, require the receipt and verify draft and console recovery.
- [x] 1.3 Run Windows-target lint, editor regressions and formatting. Record the native execution boundary.

## Local evidence

Both real editor PTY cases and five editor unit cases passed on macOS, including interruption, draft retention, undo, private file replacement and terminal recovery. The platform and TUI Windows-target lints and formatting passed. Windows ConPTY must verify that the second editor receives and acknowledges the interrupt in the native PR job.
