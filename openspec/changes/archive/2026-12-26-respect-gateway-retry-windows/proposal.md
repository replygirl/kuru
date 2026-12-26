# Proposal

## Why

The receiver drops a valid retry interval when it exceeds two minutes. A Discord session start or a throttled poll can then repeat in one second during a long service restriction.

## What Changes

Keep the server minimum for receiver retries. Retain the short limit for repeating a rejected reply, honor cancellation and document the distinction.

## Capabilities

### Modified Capabilities

## Impact

The gateway transport owns the response fields. The CLI receiver owns the retry clock. No credential, configuration or protocol change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
