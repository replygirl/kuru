# Proposal

## Why

Windows job 159345324952 timed out on the first stock PowerShell command in the runtime publication test. The runtime binary lacks the stock engine warm-up already used for timed commands in the terminal fixtures.

## What Changes

- Call the existing once-per-process warm-up inside the test's cleanup scope, before it creates its memory store, in `packages/kuru-runtime/src/engine.rs`.
- Keep both real shell commands, the production timeouts and all checks of output, permissions and transcript history.

## Impact

One bounded preparation on Windows for this test binary. The helper is a no-op on other hosts. Production shell behavior stays unchanged.
