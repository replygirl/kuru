# Proposal

## Why

Slow consumers, temporary verification errors and short outages could lose a resumable Discord session or a pending private message.

## What Changes

Keep the pending message and the verified sequence through transient failures. Distinguish expired sessions, bound audio by progress, classify temporary download errors and reuse native TLS configuration.

## Capabilities

### Modified Capabilities

## Impact

Discord gateway transport, shared private-media HTTP helpers, native certificate dependency, protocol docs and fixtures.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
