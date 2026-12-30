# Proposal

## Why

A long prompt can push the answer out of sight, particularly on a short terminal. After reading older exchanges, getting back to a live reply can take many pages.

## What Changes

- Compact long public prompts in the interactive transcript with per-message expansion by click or keyboard.
- Keep selection, full-text search, public copies and the stored conversation intact across folding and resizing.
- Show a direct way back to the latest messages while reading older content and restore follow mode through the existing navigation path.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-transcript-navigation` — fold public prompts and return to the current tail in one action.

## Impact

The apps/kuru-tui conversation layout, navigation, key catalog, tests and terminal guides change. There is no new storage, model input or runtime authority.

## Surfaces

- [x] interactive — terminal conversation controls
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
