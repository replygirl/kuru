# Proposal

## Why

The Windows interruption check expects empty JSON output even after a completed write. The public headless run contract calls for settled tool metadata on writable output.

## What Changes

- Exercise the public failure report in `apps/kuru-tui/tests/support/headless.rs` on every host and check the interrupted report with Windows process-group cancellation.
- Keep the closed pipe, exit status, privacy and no-replay assertions.

## Impact

One extra isolated failed run in the CLI fixture. Production behavior and CI selection are unchanged.
