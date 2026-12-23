# Proposal

## Why

A conforming Streamable HTTP server can prime an event stream, disconnect it before answering, or expire a session between turns. Kuru currently disables those aliases and can also reject a successfully stored OAuth client identity after URL normalization.

## What Changes

- Resume an interrupted response with a cursor-bound GET under the original request's byte budget. Preserve the server's pacing, headers, cancellation and bidirectional request handling.
- Recover once from session expiration under the alias lock. Rebuild the filtered catalog before publishing routes and report the original tool call as failed without replay.
- Compare the exact Client ID Metadata Document URL throughout login and later use. Document the hosted document, native loopback callback and required server advertisement.
- BREAKING for configurations that used a bare host or root path for client metadata or supplied `Last-Event-ID` as a static header. Use a document path and let Kuru supply the event cursor.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` — resume interrupted Streamable HTTP responses and recover expired MCP sessions.
- `mcp-oauth` — bind configured metadata identities exactly and refuse unadvertised metadata registration.
- `configuration-schema` — enforce a metadata document path and protocol-owned cursor header.

## Impact

Changes affect `kuru-connectors`, `kuru-core`, their native tests, the configuration schema, protocol and configuration guides, and published MCP reference. No wire revision, runtime API, credential migration or new runtime dependency is needed. The connector tests use Tokio's controlled clock.

## Surfaces

- [ ] interactive — CLI and TUI controls are unchanged
- [ ] deploy — packaging and workflow topology are unchanged
- [x] integration — MCP Streamable HTTP, OAuth and schema contracts
- [x] agent-behavior — tools remain usable after bounded session recovery
