# Proposal

## Why

A list refresh can fail even though the configured MCP session is still serving the known tools. Throwing away every route on that failure prevents useful work. Replaying an expired or differently authorized route can instead disclose data to the wrong destination.

## What Changes

- Retain the last complete catalog within one active client. Recover only that exact live projection on a conclusive listing failure with unchanged authority, connection and route evidence.
- Display known metadata as stale after losing that evidence and refuse dispatch. Keep names-only fallback entries out of provider offers and clarify CLI diagnostics. Preserve the stricter cross-process cache, authentication and explicit logout boundaries.
- Scrub RPC error text, reject conflicting session identity, and verify both transports with native fixtures and documentation.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` limits failure isolation to allow an intact live listing after a failed refresh.
- `mcp-catalog-controls` distinguishes retained live routes from display-only metadata.

## Impact

Connector-side MCP listing, stdio worker, HTTP response checks, catalog and CLI status projections and configuration and protocol guides. No provider, storage or configuration format changes. Notification-driven scheduling follows separately.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
