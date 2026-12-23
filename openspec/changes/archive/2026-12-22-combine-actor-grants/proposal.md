# Proposal

## Why

Peer consultations and tool continuations both contribute to the next
actor request. The merged path must preserve visibility, receipt limits and
recovery while the memory view follows the mode's published layout.

## What Changes

Carry the existing grant and result allowance together in tool batches.
Place the admitted consultation result in the single bounded receipt.
Keep anonymous replies anonymous, omit withheld replies and retain the
same visibility checks on errors and recovery. Maintain the existing
candidate and ordinary actor boundaries.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Runtime dispatch, actor work and tool tests. No new user controls, storage
format or private RPCs. Keep the previous tests and add a combined fixture.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior — admitted peer inputs and actor context limits
