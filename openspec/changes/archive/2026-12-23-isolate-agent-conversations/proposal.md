# Proposal

## Why

The listener echoes a remote context while running every request in the startup session. Two conversations can then share history and collide on one caller-supplied message ID. A lost reply can be distinguished from a new request only after the runtime selects the right session.

## What Changes

- Bind each inbound conversation to its own retained Kuru session and select it through the existing checked session driver. Generate and return a fresh context when a caller omits one.
- Record optional typed ingress provenance and update time with each affected turn journal, retain legacy reads, and check the conversation, sender role and exact target before reusing an answer.
- Refuse incomplete, removed, conflicting and unowned sessions. Preserve interrupted and uncertain outcomes without silently restarting work.
- Validate text-only requests before selection, expose precise protocol refusals and document the conversation contract.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `chat-harness` covers independent A2A ingress conversations and protocol errors.
- `versioned-memory` covers durable origin and checked session binding for inbound turns.

## Impact

Touches runtime ingress, session selection, turn journal metadata, focused fixtures and protocol documentation. It adds no SQL migration, private RPC, task API, control API or new provider transport. Task operations and streaming follow this binding.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
