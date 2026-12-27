# Proposal

## Why

At 80 columns the command palette offers “↵ accept” beside the sole value matching `/mode dia`. Before the user selects that value, the key sends the literal draft and Kuru reports an unknown mode. Personal bindings can even give the advertised action a different key from the one that submits the draft. Pressing the advertised Alt+T before choosing a value then inserts a stray t.

## What Changes

When the composer still handles submission, show its binding and say that the draft runs as typed. When the palette handles the key, show the configured accept binding. Keep an inactive accept shortcut out of the draft. Preserve command cycling, the selection requirement, explicit submission and existing compact layouts.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The terminal command palette, footer, real terminal and key binding checks, and the terminal controls guide. No new keys, settings, command dispatch, storage or provider changes.

## Surfaces

- [x] interactive — correct an action hint in the composer
- [ ] deploy — unchanged
- [ ] integration — unchanged
- [ ] agent-behavior — unchanged
