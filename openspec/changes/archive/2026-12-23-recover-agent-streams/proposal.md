# Proposal

## Why

A configured peer can now offer a real task stream. A sender that consumes only a synchronous reply loses progress and cannot reconnect or cancel remote work safely. A transport interruption leaves a message send ambiguous.

## What Changes

- Choose SendStreamingMessage on a compatible streaming card. Preserve ordinary SendMessage for a peer that omits the capability.
- Decode bounded A2A 1.0 events and use only an authoritative terminal result. Keep unsupported content explicit and peer credentials private.
- Recover a dropped stream with checked task reads, a subscription and a narrowly scoped lookup where the first acknowledgement was lost. Never repeat the original message.
- Propagate turn cancellation to an identified active task and wait for the outcome. Keep ambiguous effects uncertain.
- Share the existing byte-line framing with MCP while retaining each protocol's own limits and recovery.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` negotiates and consumes streaming A2A replies under the existing permission and route controls.

## Impact

Change the connector, runtime tool call, local HTTP and native Kuru fixtures, and protocol and configuration guides. No new tool, model-selected endpoint, credentials, task database, MCP selector, session-control API or dependency.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
