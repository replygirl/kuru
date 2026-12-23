# Proposal

## Why

Native Windows platform coverage failed in run 51189292513. Its LCOV artifact 17605879651 showed that the separate platform suite never released mouse capture or queued native click and wheel records, even though the TUI suite exercises them.

## What Changes

- Extend the `test-support` private console check in `packages/kuru-platform/src/windows/console.rs` to inspect the released mode, restoration and exact record sequence in the existing isolated console.
- Name the mouse contract in the native `windows_commands` test.

## Impact

One existing fixture exercises more of the Windows platform. The line gate and shipping behavior are unchanged.
