# Proposal

## Why

The terminal and script surfaces each drive their own conversation today. A person using the terminal should be able to attach an editor to that same conversation, see the same pending work and decide exactly which connection can participate.

## What Changes

- Register the terminal as the original authorized client of the runtime control service and publish its existing authenticated local endpoint.
- Route terminal prompts, additions, waiting work, review decisions, cancellation and session changes through the shared controls. Keep UI-only commands and presentation local.
- Expose attached clients, explicit drive grants and the shared waiting order. Restore terminal modes on detach and finish accepted work through the existing session owner.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-control` gains the native terminal as its original client.
- `interactive-composer` keeps local editing and draft ownership within the shared waiting order.

## Impact

The runtime control service, terminal loop, command registry, CLI launch context, private IPC listener, PTY tests and public operator documentation change. There is no storage or remote network change.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
