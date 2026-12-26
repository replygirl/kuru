# Proposal

## Why

An async test outside the memory closing scope can leave a supervisor alive after the test finishes. The existing source guard checks the whole library and integration files that open stores.

## What Changes

- Enclose the new macOS microphone metadata test in the existing closing scope.
- The earlier UI, attachment, queue, plain input and Rust SDK host tests already gained that scope with their respective features.

## Impact

The change affects the added metadata test in `tests/embedded_runtime.rs`. Keep the existing process assertions and source guard.
