# Proposal

## Why

A running session excludes a second driver. People also need to follow that same work from another terminal or editor without opening a second driver or handing an editor access to all the project's memory.

## What Changes

- Add a local session host and an attach relay. A host can accept a turn from its initial client. Additional clients observe the same public snapshots and activity through a separately versioned protocol.
- Authenticate the private endpoint and bound the event stream, including reconnect and loss recovery.
- Clarify driver exclusion, preserve the project memory service boundary, and document the supported methods.

## Capabilities

### New Capabilities

- `session-control` covers the live host, local handshake and observation of one conversation.

### Modified Capabilities

- `session-lifecycle` permits explicitly attached clients while preserving exclusive driving.

## Impact

Runtime session coordination, private IPC in the application, CLI parsing, command and protocol documentation, real subprocess fixtures. Uses existing platform primitives. No public listener, additional engine or memory migration.

## Surfaces

- [x] interactive
- [x] deploy
- [x] integration
- [ ] agent-behavior
