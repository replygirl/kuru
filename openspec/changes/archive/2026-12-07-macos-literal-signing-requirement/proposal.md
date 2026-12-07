# Proposal

## Why

The signed and notarized macOS executable failed the release publisher check in run 47902477897. Apple codesign interpreted the inline requirement as a file path, and the verifier discarded its diagnostic.

## What Changes

Pass the existing Developer ID and Team ID predicate as literal requirement text and retain the native verifier's bounded error diagnostic. Exercise the native verifier on both matching and failing requirements.

## Capabilities

### Modified Capabilities

## Impact

The shared release verifier in kuru-delivery is used before packaging and on the extracted candidate. The publishing policy and credentials stay the same.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
