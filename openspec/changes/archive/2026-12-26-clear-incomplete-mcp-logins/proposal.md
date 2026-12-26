# Proposal

## Why

A Windows login partly restored by older overlapping Credential Manager calls may be unusable and impossible to remove through explicit MCP logout.

## What Changes

Let logout retire available chunks only for the checked stable generation. Keep ordinary credential reads strict, distinguish a missing native item and document recovery when no manifest survives.

## Capabilities

### Modified Capabilities

## Impact

MCP sign-out and shared native credential diagnostics. No automatic deletion, service enumeration or change to provider authentication.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
