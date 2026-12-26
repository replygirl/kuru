# Proposal

## Why

Slack's socket start puts connection setup and the opening message under a single 15 second deadline. Discord can also drop an advancing upgrade or greeting when delivery in fragments exceeds that total.

## What Changes

Measure stalled setup and message transfers at the shared socket boundary. Give a newly connected peer a fresh greeting wait. Preserve frame caps, destination checks, queue limits and Discord heartbeat deadlines. Control traffic alone cannot replace a required greeting.

## Capabilities

### Modified Capabilities

## Impact

Private Slack and Discord WebSocket paths and fixtures in `packages/kuru-gateway` and the protocol notes in `docs/protocols.md`. No configuration or default permissions change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
