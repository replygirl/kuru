# Proposal

## Why

The memory client builds its hello from the discovered endpoint and copies the owner's version. A client built before fork or operation progress could claim the newer protocol accidentally and be admitted before finding a response it cannot decode.

## What Changes

- Send the version supported by this client independently of the discovery record.
- BREAKING for a running service only. Move the private handshake to a fresh protocol major so earlier clients that echo an owner's number decline before sending a frame. Preserve endpoint identity, proof and schema checks.
- Exercise negotiation on real in-process byte streams and update the service contract pin and operator guidance.

## Capabilities

### New Capabilities

### Modified Capabilities

- `project-memory-service` — the client must declare its own wire version before any admission.

## Impact

Only private memory IPC, the protocol fixture and its tests and documentation. No persisted schema change. A live older owner or client must finish before reconnecting across the boundary.

## Surfaces

- [x] interactive — compatibility diagnostic and close-or-match guidance
- [ ] deploy
- [x] integration — the private client and owner protocol
- [ ] agent-behavior
