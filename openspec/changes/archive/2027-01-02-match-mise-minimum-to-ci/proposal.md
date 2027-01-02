# Proposal

## Why

The root permits mise 2026.9.13, which reports that the pinned npm package is missing during locked setup. CI uses 2027.1.1, so its passing checks leave contributors on the older minimum with a broken setup.

## What Changes

- Require the CI version as the single hard minimum for the checkout.
- Keep the minimum and workflow pins together on future updates and document the same requirement for source builds and maintainer setup.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The root `mise.toml` and the installation, development and dependency guides change. The existing workflow pins, tool lockfiles, application and release behavior stay unchanged.

## Surfaces

- [x] interactive — an older mise must report the required version before setup
- [ ] deploy — CI already uses the required version
- [x] integration — mise resolves locked tools in the root and both npm configurations
- [ ] agent-behavior — no prompt or runtime changes
