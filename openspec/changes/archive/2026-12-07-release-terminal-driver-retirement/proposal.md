# Proposal

## Why

The concurrent terminal fixture queries the owner immediately after closing a synthetic summary driver's socket. Owner EOF handling is asynchronous, so the release test can observe its transient third claim.

## What Changes

- Update `apps/kuru-tui/tests/terminal.rs` to observe retirement of the exact synthetic driver under a bounded wait while retaining the exact original terminal claims.

## Impact

Test-only synchronization; no runtime or workflow behavior changes. Verify the focused real PTY fixture and Rust formatting.
