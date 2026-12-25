# Proposal

## Why

`kuru tools` can hang forever when a configured stdio MCP server fails its first request. The session worker reports the failure and exits. The woken caller then queues a close, and that close can land in the worker's channel too late to be received and too early to be refused. The caller waits for a reply that no one can send, while every other configured server stays connected.

Ubuntu job 159345325025 stopped this way for 43 minutes until the runner cancelled it, leaving only `kuru` and one idle MCP fixture. The same close path serves chat, headless runs and shutdown.

## What Changes

- An exiting MCP worker closes its command channel and releases every accepted command before its receiver is dropped.
- A close that races the exit returns the recorded cleanup outcome. A confirmed cleanup stays confirmed and an unconfirmed one is still reported as such.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only the stdio session worker in `packages/kuru-connectors/src/rpc.rs`. The `provider-tools` requirement that a later close returns the same completion "without waiting for an abandoned command" already covers this. Process ownership, cleanup limits, invocation holds and error text do not change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
