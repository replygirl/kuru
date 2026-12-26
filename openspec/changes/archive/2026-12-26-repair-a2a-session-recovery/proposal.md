# Proposal

## Why

An interrupted A2A turn can leave a conversation permanently blocked after restart. A lost binding reply or memory owner can also strand requests and task streams on stale state. Repeated previews can exhaust a connection's transport budget before an otherwise bounded final result arrives. A loopback listener behind an authenticated gateway cannot advertise the exact public endpoint clients require.

## What Changes

Recover a checked pending conversation without replaying uncertain effects. Refresh task reads after reclaiming a lost session. Keep discarded progress, transport framing, events and retained output separately bounded. Let the operator publish an explicit gateway URL while keeping the listener on loopback. Check shutdown with a nonreading client and correct the description of which parts can send.

## Capabilities

### Modified Capabilities

## Impact

The inbound runtime, outbound connector, `kuru serve` options, local fixtures and user guides. Existing task identities, role and endpoint checks, admission rules and bearer-token handling remain in force.

## Surfaces

- [x] interactive — operator command
- [x] deploy — gateway address and listener recovery
- [x] integration — authenticated A2A 1.0 JSON-RPC and event streams
- [ ] agent-behavior
