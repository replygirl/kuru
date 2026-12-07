# Proposal

## Why

Release 47857295872 imported the expected signing identity and Developer ID G2 intermediate but codesign could not select the identity. The ephemeral keychain was outside the user search list used for chain building, and the script did not check which imported identity was valid.

## What Changes

- Register the ephemeral keychain during macOS signing and restore the original search list on exit.
- Resolve the configured certificate name in that keychain to one valid signing fingerprint. Report the scoped inventory if selection fails.
- Cover identity selection, signing and cleanup in the delivery signing fixture and document the bundle requirements.

## Impact

The macOS Release build uses the existing signing and notarization settings.

## Surfaces

- [ ] interactive
- [x] deploy
- [x] integration
- [ ] agent-behavior
