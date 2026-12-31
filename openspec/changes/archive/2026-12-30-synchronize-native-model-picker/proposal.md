# Proposal

## Why

The Windows selector test timed out on the model picker in job 163698942749. Its wait for `demo` also matches the model and provider before a turn has completed, and the picker cannot open during a turn.

## What Changes

- In `apps/kuru-tui/tests/windows_terminal.rs`, require the demo reply in a completed, idle composer frame before sending the real F2 input. Wait for the saved model and explicit effort receipts before starting the next picker interaction.

## Impact

Only the native ConPTY selector test changes. Keep its key sequences, time limits, persistence checks and actual runtime intact.
