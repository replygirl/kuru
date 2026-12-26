# Proposal

## Why

A client can receive an unavailable response even after an ordinary MCP turn has committed. Read-only inspection can also claim an empty roster for a legacy store, and failed requests leave no useful local diagnosis.

## What Changes

Keep settled public turns through cleanup diagnostics, explain failures locally, check legacy state before a cold roster and preserve the write context for outside mail. Count actual output progress for the MCP reply deadline.

## Capabilities

### Modified Capabilities

## Impact

MCP stdio server, CLI workspace lifetime, runtime outside delivery and platform line output. No new client tools or authorities.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
