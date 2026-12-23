# Proposal

## Why

The composer cycles through invisible command names. People have to remember syntax and cannot tell what will happen to a command submitted during work.

## What Changes

Show a scrollable list as a slash name is edited, with registry usage, short descriptions and the active work policy. Keep one selection through arrow navigation and completion. Protect consequential actions from accidental submission and offer argument values already available to the view.

## Capabilities

### New Capabilities

### Modified Capabilities

- `command-registry` covers visible name and argument completion, selection and submission.

## Impact

Changes the terminal app registry, composer interactions, layout, native PTY tests and usage docs. No provider lookups, dependency or storage changes.

## Surfaces

- [x] interactive — terminal composer and help
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
