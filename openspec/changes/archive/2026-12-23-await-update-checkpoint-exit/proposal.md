# Proposal

## Why

The Unix update interruption test failed on macOS with `checkpoint root not reaped: NotExited`. The fixture checked once after a 10 ms poll even though its cleanup deadline allowed 10 seconds.

## What Changes

- In `packages/kuru-delivery/tests/update_trace.rs`, poll the retained owner until it observes and reaps the root, reports a terminal failure or reaches the existing deadline. Keep the group, trace and recovered image assertions at all three checkpoints.

## Impact

This is a test-only synchronization correction. The normal fast path can finish immediately. No change to the updater, owned process policy, cleanup deadline or CI selection.
