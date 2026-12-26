# Proposal

## Why

A control connection to a slow client can close in the middle of an actively draining snapshot. The same fixed ten-second total applies when a peer is still sending its initial frame.

## What Changes

Renew the control I/O wait only when bytes move. Preserve the frame cap, ordinary idle reads, mandatory flush and stalled client cleanup.

## Capabilities

### Modified Capabilities

## Impact

Terminal control I/O and tests, the existing standard stream bridge where shared, and protocol documentation. No new settings or dependencies.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
