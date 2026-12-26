# Proposal

## Why

People need to start and stop the microphone and cut off playback without installing a helper program. Device loss and refusal must be testable without opening a developer's own microphone.

## What Changes

- Add an opt-in platform boundary for one bounded mono capture or one interruptible playback.
- Report fixed errors on loss, denial and inactivity. Exclude silent fallback devices in production.
- Exercise native device callbacks through an isolated test backend and injected failures.

## Capabilities

### New Capabilities

- `audio-devices` — acquire and release bounded native speech streams.

## Impact

The platform crate gains an optional dependency compiled from pinned vendored sources, Windows-target lint support and build documentation. Application launch, recognition, synthesis, consent and UI remain separate.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — native system audio
- [ ] agent-behavior
