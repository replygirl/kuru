# Proposal

## Why

An MCP client can still be draining or proving child exit when a fixed close or shutdown timer reports failure. Shutdown needs to follow the owner, let other aliases settle independently and return an honest refusal when native progress stops.

## What Changes

- Observe close admission, graceful EOF, native tree progress, pipe settlement and worker retention. Trigger shutdown from the existing close or cancellation decision and keep its existing ownership checks.
- Give each alias one concurrent cleanup attempt and distinguish lock contention from a transport that has begun closing.
- Detect a stopped process cleanup using non-authorizing progress observations from the existing native handles. Repeated samples and unlimited noise must not prolong the wait.
- Verify ordinary close, cancellation, stalled ownership and advancing HTTP or stdio cleanup with controlled time and real peers.

## Capabilities

### New Capabilities

### Modified Capabilities

- `provider-tools` covers MCP shutdown, bounded diagnostics and native ownership after cancellation.
- `native-platform` supplies read-only progress evidence from retained process trees.

## Impact

This change touches MCP and RPC cleanup in kuru-connectors, safe progress observation in kuru-platform, focused fixtures and protocol documentation. Existing authorization, request delivery, tool schemas, deployment, provider traffic and credentials remain unchanged. Hook and shell execution policy will use a separate change. No migration, dependency or new configuration is required.

## Surfaces

- [ ] interactive — no new user controls or output
- [ ] deploy — no change in deployment or process provisioning
- [x] integration — MCP shutdown spans HTTP and native stdio peers
- [ ] agent-behavior — no changes to prompts, tools or model routing
