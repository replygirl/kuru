# Proposal

## Why

The real A2A stalled-client case runs outside the runtime suite's closing scope. Its behavior passes but the existing ownership audit rejects the test.

## What Changes

- Place the entire real socket fixture in the existing teardown scope in `kuru-runtime/src/server.rs`.

## Impact

Test teardown only. Keep the network operations, shutdown order and guard unchanged.
