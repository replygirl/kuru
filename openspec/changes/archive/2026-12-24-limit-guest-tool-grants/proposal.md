# Proposal

## Why

A paired guest can act under the workspace's configured rules. A permission the person remembered during a different interaction would be an unintended grant to that guest.

## What Changes

- Add a checked guest constructor to the connector's existing permission service. Preserve the complete binding, selector checks and configured rules.
- Keep session and persistent grants unavailable on this path. An unresolved ask requires a fresh once answer for that invocation.
- Exercise the same reviewed workspace under ordinary and guest services. Verify the two grant scopes and observed file effects through the connector.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` — tool decisions for a guest without the user's remembered grants.

## Impact

Only `kuru-connectors` and protocol documentation change. Existing construction, stored authority, user settings, model contracts and tool defaults remain unchanged. The upcoming local gateway selects the appropriate service. No messaging adapter or CLI command is introduced here.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior — tool authority when a guest requests an operation
