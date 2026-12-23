# Proposal

## Why

The ConPTY fork fixture reached the populated name editor and still waited for an empty composer cursor. Its captured frame already displayed the expected value and prompt.

## What Changes

- Wait for the completed populated composer in `apps/kuru-tui/tests/windows_terminal.rs` and verify the naming prompt on that frame.

## Impact

One fixture assertion changes. Keep the native fork, identity, restoration and zero-inference checks and the existing wait limit.
