# Proposal

## Why

The macOS coverage job for the tool refresh failed the five-entry
composer history check after abrupt EOF. The final wait in the two-terminal
fixture can match the first reply while the surviving prompt is still a draft.

## What Changes

- Give the last provider reply its own marker in `apps/kuru-tui/tests/terminal.rs` and require it in the completed idle frame before closing the second PTY.
- Keep the real owner, independent sessions, EOF and exact restart checks intact.

## Impact

Only the terminal test changes. It exercises the updated PTY parser and
coverage toolchain without changing product behavior, timeouts or CI scope.
