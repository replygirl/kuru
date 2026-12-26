# Proposal

## Why

A device that fails to initialize after receiving a callback can strand the callback in the pinned audio backend. Repeated playback attempts can then retain entire recordings, while failed captures can retain an unused 8 MiB allocation each. Our device contract also implies Kuru can always recognize a microphone permission refusal even when the backend only delivers silent frames.

## What Changes

Give the stream ownership of the PCM and limit each callback to temporary access. Exercise real initialization failures and live null streams without opening a system device. Document the difference between explicit refusals and silent input.

## Capabilities

### New Capabilities

### Modified Capabilities

- `audio-devices` requires buffer release on a failed open and describes failures reported by the backend.

## Impact

Changes are confined to the optional audio implementation, tests, platform guide and contract. The API, native dependency, audio format and permission model stay unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — native audio callbacks and error boundaries
- [ ] agent-behavior
