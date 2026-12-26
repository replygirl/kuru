# Proposal

## Why

An attended question retry is covered by the managed-store closing scope, but two imports precede that scope. The runtime guard requires that scope to occupy the entire test body and rejected the fixture on Ubuntu.

## What Changes

- Keep both local imports within the store scope in `packages/kuru-runtime/src/engine/turn_inputs.rs`.
- Exercise the runtime source guard and the original non-UUID retry against a private memory service.

## Impact

The retry assertion, runtime behavior and existing guard are unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
