# Proposal

## Why

Discord messages already have a checked identity and delivery policy. A gateway needs a live connection to receive them during a long turn and to report the real outcome of a reply.

## What Changes

- Authenticate a Discord bot, connect to the Gateway, keep the session alive and resume bounded interruptions.
- Verify private rooms and use existing audience checks. Make attachment transfer an explicit operation.
- Send text parts and optional reply audio to the original channel. Preserve rate limits and uncertain outcomes.
- Exercise outbound requests and recovery against a loopback fixture. Document the bot permissions and limits.

## Capabilities

### New Capabilities

- `discord-transport` — authenticated Gateway events and bounded HTTP delivery for Discord.

### Modified Capabilities

None.

## Impact

Changes the messaging package, shared dependency pins, lockfile and protocol reference. The caller still owns local pairing, disclosure, session admission and any decision to send a reply.

## Surfaces

- [ ] interactive — existing local command syntax stays unchanged
- [x] deploy — outbound secure WebSocket and HTTPS with the selected bot
- [x] integration — Discord API v10
- [ ] agent-behavior — existing message adapter only
