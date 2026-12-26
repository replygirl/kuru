# Proposal

## Why

The shared sender for configured providers would send ChatGPT dictation with a fixed startup deadline. It would also lose the login check immediately before each attempted upload.

## What Changes

- Route the subscription recording through its existing progress-aware upload helper on every attempt, with identity from the send policy.
- Keep API transports, configured provider diagnostics and scoped configuration checks working when joining the existing changes.

## Capabilities

### Modified Capabilities

## Impact

`packages/kuru-connectors/src/providers.rs`, the subscription dictation helper, `kuru-core` configuration and the CLI doctor. No new endpoint or credential format.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
