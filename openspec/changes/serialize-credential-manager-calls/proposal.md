# Proposal

## Why

On Windows, Kuru can lose an MCP login it has just saved, or keep a token it has just deleted. Windows Credential Manager loses updates when different credentials are written and deleted at the same time. Kuru's lock covers one alias, so another alias, session or process can call Credential Manager in the middle of an operation.

The generation checks notice and stop with `MCP OAuth native credential changed`. Main's Windows on Arm job 159981012596 failed this way while creating a credential after a logout. Windows job 158932147016 failed earlier in the same create, while publishing the manifest. Both ran beside other tests that use the native store.

## What Changes

- On Windows, every Credential Manager call Kuru makes holds one lock shared by all of the user's Kuru processes. Calls for different aliases no longer overlap.
- A process that exits while holding the lock does not block the others.
- If the lock cannot be used, the credential operation reports the native store as unavailable.

## Capabilities

### New Capabilities

### Modified Capabilities

- `native-secret-storage`: operations on different records must not disturb each other.

## Impact

`packages/kuru-platform`: the native secret store and a new Windows-only lock. macOS, Linux, record formats, alias locks and generation checks do not change. Other software that calls Credential Manager directly can still collide with Kuru.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
