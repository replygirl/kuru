# Proposal

## Why

The provider-facing MCP name is intentionally opaque and unique. Today people and software must parse prose to identify which configured server supplied a tool, and a stored call lacks that information if the live server later changes.

## What Changes

- Add structured server alias and original name to known live and stale catalog entries and admitted tool uses.
- Retain that identity from the checked offer in the private tool use and projected card, event and headless summaries. Keep unrecognized and ordinary calls unlabelled.
- Carry the optional field in a versioned private protocol update while preserving existing rows, event envelopes, provider payloads, filters and permission identities.
- Test disclosure bounds, replay, alias collisions and the real terminal and command paths and update the guides.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` retains typed MCP identity in the catalog without extending provider schemas or authority.
- `content-block-messages` stores checked identity with a tool use and keeps old messages readable.
- `typed-runtime-events` projects the same identity into bounded event details.
- `tool-cards` presents that identity on the admitted call.
- `headless-run-stream` carries safe identity in public tool statuses.

## Impact

Core message and spec types, discovery and provider projection, private memory protocol, runtime admission and events, terminal cards, headless status and user guides. The memory service needs a new coordinated protocol minor. No SQL migration or fresh lookup of stored history.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
