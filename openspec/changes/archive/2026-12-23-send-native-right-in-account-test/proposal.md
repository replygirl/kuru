# Proposal

## Why

The Windows fixture rejects Right before the account-switch confirmation can run. Only the modified Right chord has an encoding.

## What Changes

- Add the plain VK_RIGHT record to `apps/kuru-tui/tests/support/windows_terminal.rs` alongside the other unmodified arrows.

## Impact

The existing native account test can exercise the confirmation without any product change or additional runner.
