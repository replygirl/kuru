# Proposal

## Why

The stdio worker queues notifications which only tests consume. A chatty peer can exhaust that queue, and long tool calls give the operator no indication of progress. Streamable HTTP messages currently bypass the same handling entirely.

## What Changes

- Handle server notifications during stdio requests and between calls, and on HTTP response streams. Discard what no caller uses without accumulating a connection backlog.
- Ask for progress when dispatching a tool. Coalesce increasing progress for that exact call into a bounded, human-only activity preview.
- Retain checked runtime ownership and existing results, idle detection, refusal of sampling and per-alias isolation.
- Exercise real stdio, HTTP and terminal behavior with isolated fixtures and document the supported behavior.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` routes MCP notifications without a long-lived queue and associates progress with one call.
- `chat-harness` presents MCP progress without adding it to the result or memory.

## Impact

Connector transport and tool dispatch, runtime tool cards, terminal rendering and tests, and protocol guides. No new trust claim, model-facing progress, additional dependency or user setting. Standing listing refresh, roots and input requests follow separately.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
