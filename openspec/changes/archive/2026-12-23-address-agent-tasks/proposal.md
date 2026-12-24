# Proposal

## Why

A client waiting on a long agent conversation needs an address it can inspect after disconnect or restart, and a way to stop work before completion. A running turn owns its session guard, so a cancellation that waits behind that guard arrives too late.

## What Changes

- Add authenticated A2A 1.0 GetTask, ListTasks and CancelTask on root and part endpoints, with exact target and retained origin checks.
- Honor SendMessage returnImmediately only after durable admission. Keep the existing direct response by default.
- Derive terminal state from the retained turn journal. A separate controller tracks only current cancellation and admission, so reads and cancellation remain responsive during a turn.
- Prove scoped listing, uncertain interruption, shutdown and restart with real memory, HTTP and native application fixtures.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `chat-harness` exposes addressable and cancellable inbound A2A work.

## Impact

Touches the runtime server, turn admission, tests and protocol guides. Uses the checked project evidence operation and the existing time dependency for RFC 3339 conversions. No second task database, user-session control, public task credentials, new storage format or private operation. Streaming follows separately.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
