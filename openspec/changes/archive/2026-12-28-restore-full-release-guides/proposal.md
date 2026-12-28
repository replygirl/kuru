# Proposal

## Why

The release note generator currently supplies only the openings of six product guides. Details after the first section heading can resolve differences between current behavior and historical commits, and relying on optional tool reads leaves those details out of the initial request.

## What Changes

Supply all six guides from the selected commit, including later sections. Increase the release context budget to 512 KiB. Keep the 100,000-byte generated Markdown guard separate and verify receipt by the pinned Communiqué client on loopback. Upgrade Communiqué to 1.12.0 and let it select its default model and provider. Retire the legacy OpenAI compatibility route after verifying native Anthropic thinking and tool replay.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The existing release-automation contract applies. The delivery helper, package tool pin and lock, Communiqué defaults, release workflow, tests and documentation change. Keep the existing scoped Anthropic secret and publication ordering. Application context and inference remain unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [x] integration
- [x] agent-behavior
