# Proposal

## Why

An MCP client can ask the pool a question but cannot hand a specific member a message to consider later. The recipient must retain control of its notes. The client needs a reliable acknowledgement even when a response was lost.

## What Changes

- Serve `remember` with its own permission selector and a closed input contract under both MCP protocol families.
- Deliver a bounded, attributed outside message into a single active recipient's history, accompanied by a durable delivery record. Return a public receipt and conversation ID after confirmed delivery.
- Keep the client label as untrusted provenance. Retain it in private history and memory export. Document how to continue, retry and refuse the call.

## Capabilities

### Modified Capabilities

- `served-mcp-tools` gains recipient-scoped outside messages and checked retry behavior.

## Impact

Shared permissions and schema, MCP server decoding, runtime routing and memory use, CLI wiring, client tests and operational references. No new service, provider call, general note mutation or public transcript entry is required for delivery.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
