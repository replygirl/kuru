# Proposal

## Why

When a selected suite has multiple batches, a test that reads stdin can consume the remaining filter list. That changes the test's input and silently prevents later affected tests from running.

## What Changes

- Isolate standard input in `packages/kuru-delivery/support/pr-tests.sh` and document the behavior.
- Extend the existing repository fixture with a consuming subprocess and verify the exact filter list across batches.

## Impact

PR native test tasks only. No changes to selection rules, permissions, required checks or release behavior.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
