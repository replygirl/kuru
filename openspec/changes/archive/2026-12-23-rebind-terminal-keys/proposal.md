# Proposal

## Why

A terminal shortcut may be unreachable on a particular keyboard or intercepted by a terminal emulator. People need to choose alternatives without losing the ability to interrupt, deny or read the current choices.

## What Changes

- Read a checked personal `keybindings.toml` once at interactive startup. Keep the shipped bindings for other actions.
- Reject malformed keys, collisions, unknown names and unsafe missing answers before taking over the terminal. Protect Ctrl+C in every context.
- Offer `/keybindings` to write the current defaults if needed and open that file using the normal editor handoff. Make restart behavior explicit.
- Show effective shortcuts and their source in help, update every active hint and keep decisions tied to displayed choices.
- Publish a checked schema and example with the interface documentation. Linear output and numbered choices follow separately.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-accessibility` — personal key selection and discoverable choices across the existing screens.

## Impact

`apps/kuru-tui` owns interactive configuration capture, binding resolution, prompts, command dispatch and native terminal fixtures. Update user documentation, the published example and schema. No provider, memory, workspace authority or permission evaluator changes.

## Surfaces

- [x] interactive — terminal startup, editor, help and decisions
- [ ] deploy
- [x] integration — published schema, example and editor handoff
- [ ] agent-behavior
