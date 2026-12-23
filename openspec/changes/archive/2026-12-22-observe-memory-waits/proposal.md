# Proposal

## Why

A published memory owner currently waits out its whole startup window even when its starter is gone. A progressing dream or actor can instead lose its waiter after a fixed duration while the protected work is still live. The harness can observe all three events directly.

## What Changes

- Give the elected starter a private lifetime pipe. Its closure ends only the pre-attachment wait, and only once attachments and accepted work have drained.
- Serialize project dreams until lease release, cancellation, owner loss or an actual acquisition error.
- Await actor acknowledgements through abort and owner-loss recovery, preserving errors, hook settlement and driver ownership.
- Inventory shipped durations by operation and observed condition, including the separate protocol, installer, startup and persistence work still to follow.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-memory-owner` — observe loss of the elected starter independently of active clients.
- `project-memory-service` — retire an empty owner after starter loss and preserve the legacy silence fallback.
- `session-scoped-memory-provenance` — keep competing dreams serialized across long holds.
- `chat-harness` — require actual actor settlement before driver recovery and session changes.

## Impact

Changes the internal memory service launch and lifetime in `kuru-memory` and the scoped native spawn in `kuru-platform`. Updates actor recovery in `kuru-runtime`, fixtures and documentation. No public command, schema, configuration, new dependency or protocol version changes.

## Surfaces

- [ ] interactive — no new commands, terminal states or controls
- [x] deploy — independent owner process lifetime and private native handles
- [ ] integration — no provider, third-party API or database format changes
- [ ] agent-behavior — no prompt, tool, model or output changes
