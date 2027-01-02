# Proposal

## Why

The TUI guard found imports ahead of the closing scope in two dependency regression tests. A review using the same rule found a new runtime accounting test outside its required scope.

## What Changes

- Move the TUI grant and file recovery fixture imports inside the existing closing futures.
- Enclose the runtime accounting cases in the same test teardown helper as other async fixtures and verify both crates' guards.

## Impact

This preserves the tests' assertions, the cleanup policy, production code and the coverage gate. No new external dependencies or service calls.
