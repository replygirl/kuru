# Proposal

## Why

The modern MCP server returns questions inside results. A supported tool call or explicitly requested resource or prompt should continue only when the local person has supplied the requested input.

## What Changes

- Handle bounded stateless input requests with Kuru's existing private form and URL review on the original terminal.
- Offer elicitation per eligible request. Preserve original arguments, validated headers and opaque state while sending only the accepted answer to that server.
- Cover user rejection, unavailable or lost ownership, omitted state, repeated questions, cancellation and interrupted transport. Keep the existing handshake behavior.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` handles modern result-based elicitation and keeps handshaken server requests distinct.
- `chat-harness` supports private review while preparing a selected prompt or resource.

## Impact

MCP client, foreground review routing through ToolHost and Harness, local draft preparation, isolated transport and terminal fixtures, and documentation. No new permission, browser authority, storage, gateway, provider or service wire change.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
