# Proposal

## Why

The parts command now uses “modeled” in its summary. Searching the palette for /mod or /model therefore shows an unrelated parts entry and the native terminal fixture times out. The per-part model selector also changed the displayed /model syntax without updating that fixture.

## What Changes

Describe the parts panel directly and keep the exact mode and model narrowing assertions against the current per-part usage. Preserve description search, command dispatch and the real terminal interaction.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only the built-in command description and the native palette fixture in kuru-tui change.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
