# Proposal

## Why

A checked answer previously kept a mutable reference to the current speaker's exchange. Provider fallback needs to retry a request without saving its inputs once per attempt. A gateway invocation must also keep its unattended consent checks when providers change.

## What Changes

- Record inputs once per successfully completed round without replaying a tool result as an effect.
- Preserve the per-actor provider, privacy filter and terminal review path. Do not mark unattended delivery as a fresh interactive session.
- Authorize only isolated synthetic destinations in successful gateway fixtures.

## Capabilities

### Modified Capabilities

## Impact

Runtime speaker requests and actor history, provider transports, terminal review and gateway session fixtures. No new configuration or account format.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
