# Share the warmed cache with the ConPTY batch fixture

## Why

The Windows batch-wave child opens an isolated test store. Without an explicit cache path it builds a second Dolt template beneath the sandbox's temporary directory, exceeding the guarded cleanup scan's depth on Windows ARM.

## What Changes

- Pass the existing warmed cache path only to this child in `apps/kuru-tui/tests/windows_terminal.rs`.
- Check that the child did not create a nested cache. Preserve both cancellation cases and the existing cleanup verdict.

## Impact

Windows terminal tests avoid duplicate provisioning. The shared sandbox, scan depth, production code and runtime configuration remain unchanged.
