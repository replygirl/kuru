# Proposal

## Why

People using the mouse can choose a visible tool permission or workspace instruction decision without leaving the review panel. A click must always belong to the request they saw.

## What Changes

- Make enabled approval choices clickable in compact and full terminal layouts, including remapped labels.
- Require a press and release on the same displayed choice of the same open request. Discard incomplete or interrupted clicks.
- Keep keyboard input, plain mode, authority, persistence rules, other reviews and all underlying controls unchanged.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-transcript-navigation` — protect review ownership while enabling the active approval buttons.
- `terminal-accessibility` — handle an explicit pointer decision independently of shortcut resolution.

## Impact

Only the interactive screens, native tests in apps/kuru-tui and terminal documentation change. The existing permission and instruction review channels retain responsibility for authorizing actions.

## Surfaces

- [x] interactive — terminal conversation controls
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
