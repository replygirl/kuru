# Proposal

## Why

The existing unusable-user-directory test fails after profile selection. Asking for available tools now fails if XDG_CONFIG_HOME names a file.

## What Changes

Skip default personal settings only when the configured home cannot contain them. Retain validation for damaged selection paths inside a real settings directory.

## Capabilities

### Modified Capabilities

## Impact

Default configuration lookup and native CLI fixtures. No selection format change or new flags.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
