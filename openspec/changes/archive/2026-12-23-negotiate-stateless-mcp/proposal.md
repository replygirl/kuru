# Proposal

## Why

Some MCP servers support only the per-request revision. The client currently insists on a handshake, which prevents discovery and calls against those servers. Protocol selection needs to remain inside each admitted connector.

## What Changes

- Probe for 2026-07-28 on stdio and Streamable HTTP and preserve the four existing handshake revisions. Show a safe version mismatch when there is no shared revision.
- Include request identity, version and capabilities on stateless calls. Enforce standard HTTP headers, validated nested tool parameter headers and header ownership.
- Retain alias isolation, cancellation, progress and uncertainty across both eras. Preserve stream resume only where the protocol permits it.
- Exercise successful and malformed peers, silent discovery, cancellation and response loss on native fixtures.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` negotiates the stateless revision and isolates transport behavior by revision.
- `mcp-catalog-controls` rejects invalid tool header declarations and protects generated headers.

## Impact

MCP client, JSON-RPC request handling, configured header validation, isolated test servers and public documentation. No server, permission selector, control, schema or private transport change. Result-based input and listing subscriptions follow in their own increments.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
