# Proposal

## Why

Many local models and third-party services expose a Chat Completions endpoint. People should be able to run ordinary Kuru conversations and tools on one of these servers while retaining control over which service sees each request.

## What Changes

- Add the explicit `chat-completions` protocol for named connections. Allow keyless connections, bind trust to the configured target, and show redacted local status.
- Prepare and size Chat Completions requests from typed messages, validate streamed responses and pair results with calls in the requesting part. Keep any raw thinking private to that part's current exchange.
- Support discovery and explicit model selection, preserve unavailable usage and rate information, and document compatibility and the separate real-server probe.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `configuration-schema` permits explicit Chat Completions routes and optional key variables.
- `workspace-trust` gates access to the selected route, including keyless endpoints.
- `provider-tools` defines request, stream and private tool-continuation behavior.
- `model-catalog` distinguishes the new protocol and its reported capabilities from other services.

## Impact

Core configuration, schema, authority checks, provider factory, connector transport, the actor dispatch boundary, CLI diagnostics, guides and native fixtures. No new credentials, storage, model downloads or external dependencies. Existing Responses and subscription connections retain their public behavior.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
