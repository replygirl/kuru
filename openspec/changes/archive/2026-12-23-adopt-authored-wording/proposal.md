# Proposal

## Why

A project can retain older instructions for its original parts after an upgrade. An existing session can also reload membership after another session adopts a different profile, silently changing which wording reaches the provider.

## What Changes

- Compare authored instructions to stored membership without mutation. Match stable identities even after rename or retirement.
- Adopt changed instructions in one conditional membership revision when opening the selected pool. Preserve memories, live changes and additions from dreams.
- Keep the admitted profile's wording in part and relationship requests. Use the current stored instructions when undo restores the roster.
- Leave the built-in wording, identity seeds and selection rules unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-policy-contract` governs identity-based wording comparison, launch adoption and retention during running sessions and dream undo.

## Impact

Changes role lookup in core and startup, prompt construction, inspection helpers and dream restoration in runtime. Adds bundled-engine tests and documents the launch behavior. No new schema, private protocol, dependency or process.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
