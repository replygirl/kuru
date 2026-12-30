# Proposal

## Why

The welcome screen displayed prompt previews from earlier sessions behind the floating Parts panel. An inspection could therefore show words from an unrelated session in the uncovered rows.

## What Changes

- Suppress welcome history and its hit targets while a dialog owns the terminal. Keep the cached entries available when returning to welcome.

## Capabilities

### New Capabilities

### Modified Capabilities



## Impact

Only the welcome renderer and its tests in apps/kuru-tui change. The session catalog, foreground inspection and click eligibility rules stay the same.

## Surfaces

- [x] interactive — terminal conversation controls
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
