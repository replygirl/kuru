# Proposal

## Why

A person with an Anthropic key should be able to use a named Messages endpoint with the same Kuru parts and tools. Treating it as an OpenAI endpoint would select the wrong authorization, context estimates and streaming protocol.

## What Changes

- Add the built-in `anthropic` route and independently configured named Messages providers. Require an explicit model, an approved endpoint and one environment key, including when settings come from the workspace.
- Translate Kuru requests and tool rounds into Messages and normalize the event stream, usage, retries and terminal outcomes. Keep signed continuation blocks in memory with their actor.
- Report the selected route through model discovery, diagnostics, the configuration schema and user documentation. Include a separate opt-in live check.

## Capabilities

### New Capabilities

### Modified Capabilities

- `provider-tools` — authorize, translate and stream Messages requests, including transient tool-round state.
- `model-catalog` — discover and measure these models on their own route.
- `context-usage-accounting` — count all input, retaining the distinction between cache reads and writes.

## Impact

The configuration and usage contracts in core, the connector factory and transport, runtime accounting and model selection, CLI diagnosis and auth status, and the configuration schema and docs. No subscription migration or automatic provider switch.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
