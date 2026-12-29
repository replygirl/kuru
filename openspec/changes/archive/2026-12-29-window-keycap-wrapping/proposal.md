# Proposal

## Why

On a 390 px phone the keyboard reference can draw Page and Down on different lines, suggesting two separate keys. At tablet widths the guide header can also draw the first link over the wordmark and the last link outside the screen before VitePress measures the menu. With scripting disabled that overlap persists.

## What Changes

- Keep each key name together in the Window theme while allowing keyboard instructions to wrap.
- Fit the existing navigation links in the guide header during initial layout and when scripting is disabled. Keep VitePress in charge of the interactive overflow menu.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only the documentation theme in `apps/kuru-docs/.vitepress/theme` changes. All content, links, keyboard commands, search, delivery and runtime behavior stay intact.

## Surfaces

- [x] interactive — visible key labels and guide navigation
- [ ] deploy — deployment topology
- [ ] integration — third-party contracts
- [ ] agent-behavior — prompts and model behavior
