# Proposal

## Why

The shipped macOS command uses the hardened runtime. A command that records a requested dictation needs audio-input authority in its signature and an explanation the operating system can show.

## What Changes

- Embed a microphone purpose string in the macOS executable and select the audio-input entitlement for that target when signing.
- Inspect a real local ad hoc signature and check the production signing invocation with isolated fixtures.

## Capabilities

### Modified Capabilities

- `local-speech` — macOS recording metadata for signed installations.

## Impact

Application build metadata, release signing arguments, native signing tests and release instructions. Existing publisher verification and release authorization stay intact. This change does not open a device.

## Surfaces

- [ ] interactive
- [x] deploy — hardened runtime signing
- [x] integration — macOS audio input and privacy metadata
- [ ] agent-behavior
