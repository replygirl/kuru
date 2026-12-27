# Proposal

## Why

The speech-enabled macOS release executable reached 146,111,392 bytes. Even before adding documentation and tar padding, that exceeds the 128 MiB expanded archive limit in existing updaters. People with those versions could no longer update.

## What Changes

Build the application for size while preserving speed optimizations for file verification, decompression and local transcription. Keep the same complete engines, model, licenses and updater contract. Exercise the real installation and update path.

## Capabilities

### Modified Capabilities

## Impact

Cargo release settings and development documentation. The archive format, native CI jobs, source installation and signed publication process stay the same.

## Surfaces

- [ ] interactive
- [x] deploy — release executable and package size
- [ ] integration
- [ ] agent-behavior
