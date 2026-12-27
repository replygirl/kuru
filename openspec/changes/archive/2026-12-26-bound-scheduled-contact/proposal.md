# Proposal

## Why

A check-in is an outbound message. A paired account or an old conversation cannot authorize one. The person must choose an existing destination, a purpose and a cadence, then remain able to stop the next send. Counting attempts in project memory would let another project or a restart ignore the person's cap.

## What Changes

Define a private, versioned opt-in and attempt record next to the checked gateway bindings. Enforce timing, local ownership, revocation and per-conversation and total daily caps in one deterministic policy. Count a durable delivery intent before any send. Reconcile interrupted transitions without repeating the external effect. Start with a controlled clock and a fixture destination. Later changes connect normal turns, platform scheduling and local controls.

## Capabilities

### New Capabilities

- `scheduled-check-ins` — opt-in, timing, caps, revocation and recovery for a scheduled gateway conversation.

### Modified Capabilities

None.

## Impact

The gateway package gains a deterministic policy, a checked state codec and a narrow receipt format. A fixture caller reloads real encoded records and submits to an isolated sink. There is no existing state to migrate. This increment cannot enable contact, register an OS job or send a platform message from the application.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — user policy and gateway authorization records
- [ ] agent-behavior
