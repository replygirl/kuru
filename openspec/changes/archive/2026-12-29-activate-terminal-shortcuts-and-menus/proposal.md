# Proposal

## Why

Printed keyboard shortcuts and menu rows look actionable. Direct mouse controls let readers use them without losing their draft or the selected queue entry.

## What Changes

- Make visible toolbar, composer and queue actions clickable. Shift-click extends the editor's existing selection.
- Let a primary click select a picker entry, insert a file path or fill a command suggestion. Retain keyboard remapping, public navigation and disabled states.
- Keep permission and workspace approval controls separate for their own explicit decision checks.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-composer` — operate visible draft actions, selection and queue entries with a mouse.
- `interactive-transcript-navigation` — allow direct clicks only in the active menu and on visible terminal controls.

## Impact

The change affects apps/kuru-tui, the native terminal fixtures and terminal documentation. Existing runtime, provider, approval and queue admission semantics stay in place.

## Surfaces

- [x] interactive — terminal conversation controls
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
