# Proposal

## Why

Windows job 160696310617 failed before native mise could install Kuru because the Cargo test executable and release documents exceeded the expanded release budget. The ordinary test needs the real instrumented executable to exercise activation and offline memory.

## What Changes

- Route only an oversized implicit debug Cargo image from the Windows mise fixture through a bounded test-support ZIP writer. Preserve the exact executable bytes, document inventory, independent input identity checks and installed digest comparison.
- Exercise selection limits and checked ZIP contents on every host. Keep explicit binaries, release-size inputs and the separate exact staged acceptance on their existing paths.

## Impact

The Windows integration wrapper, delivery acceptance support and delivery archive test support change. No new release build, production limit, installer exception or workflow step is needed.
