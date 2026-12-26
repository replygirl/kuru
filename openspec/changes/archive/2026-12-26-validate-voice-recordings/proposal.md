# Proposal

## Why

A damaged Ogg page can disappear from a decoded voice message without reporting failure. Variable-rate MP3 messages can lose their ending when a duration estimate is treated as exact. A complete streaming WebM can fail at its final element while repeated index references in a seekable recording can make metadata work grow far beyond the input.

## What Changes

Check page continuity, complete audio frames and WebM element boundaries. Keep general audio reads forward-only and reserve seeking for the MP4 reader. Exercise the real WebM Opus and MP4 AAC paths with synthetic input. Describe the connector as a conversion available to callers.

## Capabilities

### New Capabilities

### Modified Capabilities

The existing `local-speech` requirement already forbids partial recordings and requires bounded normalization.

## Impact

The changes affect incoming voice decoding in kuru-connectors, focused fixture coverage and the developer guide. They preserve the existing caller API, codecs, input and output limits, transcription authorization and channel responsibilities.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — in-memory voice containers and the pinned decoder
- [ ] agent-behavior
