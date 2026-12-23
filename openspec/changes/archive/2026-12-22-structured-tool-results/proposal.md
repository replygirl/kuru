# Proposal

## Why

A part can receive half a JSON object from a successful tool. An offset can also move past unread lines, and repeating a shell command to recover the middle can duplicate an effect.

## What Changes

- Size each result against its share of the next request. Cut projected text at safe boundaries and retain essential structured fields.
- Base line paging on the lines delivered to the part.
- Offer a private `tool_result_read` call for reading retained redacted output during the current session.
- Publish the path from producer capture through hooks, current results and history.

## Capabilities

### New Capabilities

### Modified Capabilities

- `provider-tools` — bounded actor receipts and private recovery
- `native-search-paging` — delivered line offsets
- `parallel-tool-execution` — a request allowance shared across a proposal

## Impact

Connector output projection, runtime request sizing, settlement and tool discovery, the protocol reference and the tools guide change together. No storage migration or new dependency is required.

## Surfaces

- [ ] interactive — existing presentation and invocation controls
- [ ] deploy — existing deployment
- [x] integration — post-tool hook payload and protocol results
- [x] agent-behavior — actor tool shape, omitted bytes and private continuation
