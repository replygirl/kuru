## Why

An older terminal fixture waits forever for an admitted turn to be dropped on input or rendering failure. The session-control contract requires the last disconnected client's admitted turn to settle.

## What Changes

- Synchronize the terminal failure tests in `ui/runtime_tests.rs` with the original client detaching in `ui/control.rs`.
- Assert the completed reply survives reopening and explicit Escape still cancels and cleans up the provider.

## Impact

Native terminal coverage exercises the managed memory backend. The stale fixture's wait for provider silence goes away. No shipped behavior changes.
