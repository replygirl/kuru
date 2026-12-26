# Proposal

## Why

On main at `3f27bc27`, macOS Homebrew acceptance stopped while connecting to the first GitHub releases page (job 160784495215). One connection timeout ended the whole job before it could check the previous release, even though the preceding updater acceptance had reached the same service.

## What Changes

Allow one more attempt to connect to the same fixed release-list page after a connection timeout. Preserve the existing connect and read limits on each request. Report a second failure and leave HTTP errors, stalled responses, page validation and all other reads unchanged.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The delivery verification client in `packages/kuru-delivery/src/published.rs`, its tests and the acceptance procedure in `docs/release.md`. No changes to the installed updater, dependencies, workflow steps or authentication.

## Surfaces

- [ ] interactive — CLI or TUI
- [ ] deploy — workflow or runtime topology
- [x] integration — published GitHub release list
- [ ] agent-behavior — prompts or model routing
