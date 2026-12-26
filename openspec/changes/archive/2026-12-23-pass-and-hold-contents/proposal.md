# Proposal

## Why

Independent records can concern the same event without containing the same account. A mode also needs to represent an explicitly shared item that someone else holds, and a message whose delivery has to wait for an observable condition. These are separate from reading someone else's notes.

## What Changes

- Extend fixture mode declarations with `memory.ties`, `memory.carried` and `peering.holds`. Accept silent members when matching a recorded combination of active units.
- Preserve who authored a contribution through pass and release. Admit only wording deliberately offered for that purpose. Keep unrelated records private.
- Hold a message until an already scheduled and authorized recipient can receive it. Resolve a transfer and record its effect together. Refuse occupied slots, stale operations and disguised sources.
- Show the person who holds a record and how to forget it. Keep transfer traces free of wording. Preserve the built-in modes.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-contract` declares and validates ties, carried content and holds.
- `mode-visibility-memory` keeps transfers and tied records inside their own permissions.
- `versioned-memory` commits moves, waiting deliveries and forget with checked storage.
- `durable-notes-inspection` identifies transfer state and source to the person.

## Impact

Changes mode declarations in kuru-core, the runtime's peer delivery and actor tools, private project memory, notes inspection and documentation. Extend the pinned private owner contract to 2.19. Reuse schema 12 and the existing session driver. Earlier project notes remain readable. No dependencies, new service, live provider requirement or built-in mode change.

## Surfaces

- [x] interactive — current note inspection and person-facing events
- [ ] deploy
- [x] integration — the private memory protocol and versioned storage
- [x] agent-behavior — declared actor tools, recall and peer delivery
