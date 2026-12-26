# Proposal

## Why

Messaging adapters need a native home for their own tokens before the executable can support setup. Reusing a subscription or MCP namespace could let one service read, replace or delete a credential belonging to another.

## What Changes

- Add a fixed gateway service and a distinct fixture service to the native credential boundary.
- Share existing noninteractive desktop checks. Bind Linux lookup, creation, interruption evidence and replacement to the selected service.
- Refuse a missing or inaccessible facility for persisted gateway secrets. Keep subscription detection and previously stored services unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `native-secret-storage` — isolated native gateway key and generation handling.

## Impact

The changes stay in `kuru-platform` and the native store documentation. Existing account names, secret limits and prior record bytes remain untouched. There are no new dependencies, message endpoints, user inputs or credential migrations. All native acceptance records use synthetic bytes in the fixture service.

## Surfaces

- [ ] interactive
- [x] deploy — fixed gateway secret namespace and noninteractive access
- [x] integration — native secret facilities on supported hosts
- [ ] agent-behavior
