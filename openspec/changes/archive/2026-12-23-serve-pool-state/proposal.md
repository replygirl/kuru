# Proposal

## Why

An external MCP client needs to know which parts it can address without starting inference or reading private memory. Kuru can discover tools as a client but currently offers no corresponding server command, and an outbound tool grant cannot represent inbound authority.

## What Changes

- Serve bounded MCP over stdio through `kuru mcp serve`. Accept the existing client revisions with a handshake and the self-describing 2026-07-28 protocol.
- Give served tools their own permission identity. Use the existing trust and grant checks on every call. Refuse an unattended ask with the matching rule shape.
- Advertise only the implemented read-only `pool_state` projection. Keep part histories, state and credentials out of discovery, responses and errors.
- Cover both forms with child-process clients, strict schema checks and public documentation.

## Capabilities

### New Capabilities

- `served-mcp-tools` defines the stdio boundary, version discovery and read-only pool projection.

### Modified Capabilities

- `provider-tools` applies the common permission system to served calls.
- `configuration-schema` keeps the new selector consistent in configuration and its published schema.

## Impact

Changes to core permissions, connector framing, the runtime pool projection, the CLI command and documentation. Existing clients and provider requests stay independent. There is no listener, new runtime binary or dependency. Later changes add ordinary turns and outside messages after validating this boundary.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
