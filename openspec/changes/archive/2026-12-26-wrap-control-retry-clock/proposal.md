# Proposal

## Why

The new receiver clock test needs the same cleanup scope as every async application fixture.

## What Changes

- Wrap the paused clock fixture in `cli/gateway/runner.rs` and retain its original assertions.

## Impact

Test teardown only. No runtime behavior or new rule.
