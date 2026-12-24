# Proposal

## Why

Kuru currently refuses every roots request. A server that supports workspace-aware operations cannot identify the directory the user actually reviewed.

## What Changes

- Declare the roots capability on the four supported connection-oriented MCP versions.
- Handle a roots request during an exchange on either transport with exactly the revalidated workspace URI. Return an empty list where the open directory belongs to Kuru's private state.
- Keep standalone client-data requests and sampling unsupported. Verify behavior with real process and HTTP fixtures and document the authority boundary.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` binds MCP root disclosure to the opened workspace and an active client request.

## Impact

ToolHost directory exclusion, MCP request routing and tests in the connector package, and protocol and configuration guides. No user setting, new root authority or MCP server changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
