# Proposal

## Why

Each shipped mode has a distinct identity. The existing terminal paints an unrecognized one as IFS, and some public lists and checks still assume there are exactly four. Someone choosing a profile needs to know what will actually run.

## What Changes

- Check the parser, configuration schema, command choices, selector, session catalog and public references against the built-in inventory.
- Give unrecognized identities a neutral portrait that still shows actual members. Keep the four existing silhouettes and the separate handling for authored modes.
- Show the correct singular or plural turn count when reviewing a conversation.
- Exercise every listed mode from fresh selection through resume and dreaming with the existing built-in declarations.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-policy-contract` — complete registration, initial selection and honest presentation of mode identity.

## Impact

Core parsing and configuration tests, terminal presentation and app fixtures, the documentation preview and command and interface references. No new mode, change to the four policies, stored data, default, permission, provider request or wire version.

## Surfaces

- [x] interactive — selector, portraits, session counts and command help
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
