# Proposal

## Why

A fast reviewer can return uncertainty while a user switches to Explicit. The decision loop can start a second inference in the same poll, before its surrounding cancellation checks run again. That sends another copy of the action and can cost a user an extra request even though the stale result cannot authorize the tool. The same scheduling gap can let an answer finish past the shared time limit.

## What Changes

- Check the session, caller and original deadline at each pass boundary.
- Discard late verdicts when recording an outcome. Preserve ordinary prompts and the usage of any completed pass.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The connector permission loop and its deterministic tests change. The existing automatic permission review specification already requires bounded, cancellable review. The user controls, provider protocols and configuration stay the same.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior — admission of an additional reviewer request
