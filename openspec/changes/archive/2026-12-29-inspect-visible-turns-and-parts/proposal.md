# Proposal

## Why

Turn labels and the parts roster show useful context, but a reader has to piece an exchange together by hand. Readers want to inspect a specific turn or see when a part last spoke without losing their place or draft.

## What Changes

- Bind turn numbers, speakers and activity metadata to the public exchange that was rendered.
- Make sidebar parts selectable and show the selected part's role and most recent public contribution in the session.
- Preserve existing copy selection, transcript navigation, tool controls, approval ownership and runtime focus.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-transcript-navigation` — inspect visible public exchanges and sidebar parts.

## Impact

The change affects apps/kuru-tui rendering, public transcript reads, event handling, tests and user documentation. No persisted history, provider behavior, global reply browser or actor routing changes.

## Surfaces

- [x] interactive — terminal conversation controls
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
