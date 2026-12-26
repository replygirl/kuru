# Proposal

## Why

A backup test failed on Ubuntu (job 160367964206) while opening memory right after another command: `verify published memory endpoint identity: pool timed out while waiting for an open connection`. Kuru had found a listener at the published port and logged in. The check then failed the whole open, although a stopped server only means that a new one has to be started.

Kuru decides once, with a first connection, whether the published server is there. SQLx treats every later refused connection as a server that is still starting and waits for it. A server that stops in between is therefore reported as slow, not as gone.

## What Changes

When the check loses its connections, Kuru asks the port again. If the system refuses the connection, no server is listening there, and the open continues as it does for any endpoint without a server. A server that still listens, or that answered with a wrong identity, keeps its original failure.

## Capabilities

### New Capabilities

### Modified Capabilities

- `memory-store-lifecycle`: a lost connection counts as an unavailable endpoint only when the published port then refuses connections.

## Impact

The private endpoint check in `packages/kuru-memory/src/server.rs` and its tests. Starting a replacement still needs the lifecycle lease, so it waits until the old server has been reaped.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
