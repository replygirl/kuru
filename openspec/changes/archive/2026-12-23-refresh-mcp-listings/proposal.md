# Proposal

## Why

A connected server can replace its tools after discovery. Ignoring its change notices leaves the next inference with obsolete offers. Polling every configured peer between provider calls would add work for unrelated aliases and increase the cost of ordinary turns.

## What Changes

- Coalesce list changes per enabled alias on stdio, active HTTP replies and negotiated standing Streamable HTTP event streams.
- Rebuild only changed listings at the next provider offer, with the usual filtering, cancellation, failure isolation and retained-session checks.
- Preserve the exact tools and hook selectors offered to every in-flight batch. Keep standalone requests outside reviewed workspace disclosure.
- Document the transport and scheduling behavior and exercise native and HTTP fixtures.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` covers unsolicited legacy HTTP streams and coalesced change detection.
- `mcp-catalog-controls` refreshes affected offers between batches without replacing held identities.

## Impact

Client-side transport, tool catalog and hook selection, runtime offer boundaries and protocol and configuration guides. No new configuration, service wire change, inbound MCP behavior or UI controls.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
