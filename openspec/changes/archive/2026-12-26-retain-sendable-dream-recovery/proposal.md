# Proposal

## Why

Reconnecting an interrupted mixed dream borrows a Windows transport across an await. The private pipe is intentionally not shareable and Windows-target compilation rejects three candidate recovery scenarios because the resulting future cannot be sent.

## What Changes

Capture the already checked attachment factory while the original connection is present, then use that owned factory to reconnect. Keep the same generation and the existing sendability checks.

## Capabilities

### Modified Capabilities

## Impact

Mixed publication recovery in kuru-memory only. No change to native pipe traits, owner selection, replay or RPC.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
