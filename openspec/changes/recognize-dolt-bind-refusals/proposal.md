# Proposal

## Why

A terminal test failed on Ubuntu (job 160200382590) because Dolt could not bind the loopback port chosen for it: `listen tcp 127.0.0.1:33123: bind: address already in use`. The supervisor retries on another port only when Dolt names the collision in one of two other sentences, so the open failed with two attempts unused.

Those two sentences come from Dolt's own dial probes, which notice a holder only if it accepts a connection. A port held by a socket that accepts nothing, or taken after the first probe, is reported by the bind itself, in the operating system's words. That third report was never recognized on any platform.

## What Changes

Treat a refused bind of the selected `127.0.0.1` port as the same collision, when its cause is exactly the system's "address in use" error. The complete log, the single deadline, the three attempts, endpoint retirement and ownership checks stay as they are.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The private startup diagnostic check in `packages/kuru-memory/src/server.rs` and its tests. The `versioned-memory` requirement already allows a bounded retry for a precise port collision report.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — startup diagnostics of the bundled Dolt engine
- [ ] agent-behavior
