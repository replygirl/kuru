# Proposal

## Why

A person looking for the right key needs to know what the current screen will do with it. Ctrl+R searches drafts in the composer and restores a session in the picker, for example. The terminal currently handles keys in several places, so a shortcut list written separately can miss an action or misstate an approval.

## What Changes

- Give every named terminal action a stable name, its current keys and the context where those keys apply.
- Route key events through that catalog before normal handlers, preserving focus, paste, editor handoff, question, image and account checks.
- Add `/help keys` to show the catalog by context, including aliases and the reserved Ctrl+C interrupt.
- Keep the shipped bindings. Configuration and a linear reading interface follow separately.

## Capabilities

### New Capabilities

- `terminal-accessibility` — discoverable keyboard actions for the interactive terminal.

### Modified Capabilities

None.

## Impact

`apps/kuru-tui` owns dispatch, help, the existing command registry and native terminal fixtures. Update the interface and command references. No provider, permission policy, storage, service or project configuration change.

## Surfaces

- [x] interactive — terminal keyboard behavior and key help
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
