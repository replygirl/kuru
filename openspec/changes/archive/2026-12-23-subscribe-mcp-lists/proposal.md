# Proposal

## Why

Stateless MCP servers send listing changes on a dedicated subscription. The client currently understands tool calls and questions on this revision but cannot update an active offer in response to these events.

## What Changes

- Subscribe only to advertised tool, resource and prompt list changes. Require acknowledgment, a matching subscription ID and the negotiated filter.
- Route long-lived HTTP POST streams and shared stdio messages through existing alias-scoped change handling, independently of active call results and progress.
- Treat explicit list freshness hints as reasons to recheck the listing at a provider boundary. Preserve the current route, approval, cancellation and no-replay rules.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` gains stateless list subscriptions on both transports.
- `mcp-catalog-controls` considers a stateless server's listing lifetime at the next eligible offer.

## Impact

Connector MCP and owned stdio transport, runtime integration tests, protocol and configuration guides. No new model tool, private wire shape, permission, persisted state, single-resource watcher, sampling or server change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
