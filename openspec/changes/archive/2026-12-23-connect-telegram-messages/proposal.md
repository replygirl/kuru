# Proposal

## Why

A Telegram bot must receive messages and reply without an inbound listener, extra executable or secret-bearing URL in a diagnostic. A tested wire parser alone cannot establish that a message, topic, rate-limit response or attachment survives real transport.

## What Changes

- Connect outward to the Telegram Bot API and verify the bot before using its room and sender identifiers.
- Return bounded poll batches with an explicit next offset. Keep delivery acceptance and retry policy with the caller.
- Provide bounded text, authorized media download and optional audio upload operations. Return explicit outcomes on rejection, rate limiting and uncertain publication.
- Test the production client against an isolated loopback fixture using fake values. Publish operational limits without claiming that a gateway process runs before the separate launcher lands.

## Capabilities

### New Capabilities

- `telegram-transport` — checked bot identity, event retrieval, file transfer and delivery outcomes for the gateway.

### Modified Capabilities

None.

## Impact

The `kuru-gateway` package gains an HTTP boundary using workspace dependencies and the corresponding lockfile entries. No added listener, database access, audio generation or provider work. Sender authority and local setup stay with their existing owners.

## Surfaces

- [ ] interactive
- [x] deploy — fixed outgoing HTTPS origins, credentials, bounded downloads and uploads
- [x] integration — Telegram Bot API and real loopback protocol fixtures
- [ ] agent-behavior
