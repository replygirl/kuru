# Proposal

## Why

A reboot can change macOS mount numbers and make Kuru forget the same project's approval, permission grants and MCP account. Replacing the device number with an inode alone would allow a different volume to reuse the decision.

## What Changes

Bind durable workspace decisions to the retained volume and object where macOS provides a volume UUID. Keep live handle checks, protect existing accounts and document recovery for older records.

## Capabilities

### Modified Capabilities

## Impact

macOS platform metadata, repository prompt manifests, workspace trust, permission grants and MCP account selection. No new configuration, gateway authorization or provider access.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
