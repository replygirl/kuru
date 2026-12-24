# Proposal

## Why

Observers can follow an active driver, but a second editor cannot yet offer a prompt or correct a running turn. Two surfaces need a shared admission order and each must keep its own draft when that order stops.

## What Changes

- Let the original client give a named attached client drive access for this connection, without giving it permission or instruction review authority.
- Add a shared bounded queue, targeted cancellation, running input and private disposition messages for waiting prompts. Use the same interactive inbox and controlled journal as terminal submissions.
- Document the methods and test ownership, revocation, interruption, late cancellation and successful draining.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-control` gains coordinated turn input, queue ownership and cancellation.

## Impact

The runtime host and application control protocol gain methods. Existing memory and review policies, supported transports and protocol version remain in effect.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
