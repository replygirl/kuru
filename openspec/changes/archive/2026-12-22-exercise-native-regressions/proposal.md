# Proposal

## Why

Windows stopped before reaching the assertions for schema refusal and session forking in the latest full run. Both fixtures must exercise the same contracts as production clients.

## What Changes

- Give the newer-backup test canonical project paths for both projects in `packages/kuru-memory/src/backup.rs`.
- Extend the committed-key encoder in `apps/kuru-tui/tests/support/windows_terminal.rs` to represent control letters, including the Ctrl+F used by the native session test.

## Impact

Existing tests retain their runtime checks for newer schema errors, unchanged backup images, fork identity, history and inference isolation. Only fixture setup changes.
