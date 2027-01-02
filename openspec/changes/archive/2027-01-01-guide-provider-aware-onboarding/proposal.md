# Proposal

## Why

New readers follow an offline echo into a walkthrough that assumes a working model and project files. Switching to a live provider currently means finding another guide and translating later examples by hand.

## What Changes

- Lead the homepage, README and first-conversation route into one live ChatGPT walkthrough. Offer other providers and a separate credential-free check.
- Carry installation, provider and configuration scope choices through relevant documentation examples. Keep source Markdown, static output and deep links useful.
- Move detailed terminal behavior into Everyday use and existing references. Preserve the site's artwork, layout and old links.
- Align repository guides and CLI help examples with the live path and retain deterministic checks where a live request would be inappropriate.

## Capabilities

### New Capabilities

### Modified Capabilities

- `public-documentation` — accessible, linked first-use guidance and selectable examples.

## Impact

The site and its checks live under `apps/kuru-docs`. The README, repository guides, Homebrew instructions and the TUI's help examples also change. Existing CLI semantics, provider transports, installation behavior, configuration schema and release workflow stay intact. No migration is needed.

## Surfaces

- [x] interactive — documentation controls, navigation and CLI help
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
