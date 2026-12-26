# Proposal

## Why

A retained-result read skipped after instruction activation produced a normal replan notice. Treating it as an executed JSON page aborted the entire turn.

## What Changes

Handle the runtime-generated notice separately from an executed result page. Prove a fresh actor request follows the skipped call. Reconcile the checked tool batch accessors, cancellation and interrupted control state with the current expression and scheduling code. Clarify which runtime fixes were present in the earlier test run.

## Capabilities

### Modified Capabilities

## Impact

Runtime tool dispatch, tool receipt projection and recovery tests.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
