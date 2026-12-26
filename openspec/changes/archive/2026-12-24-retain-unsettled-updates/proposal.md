# Proposal

## Why

Telegram confirms messages when a client advances its polling offset. A running receiver must be able to see a later approval while earlier work is still unsettled, without confirming that earlier delivery. After a quiet week a stale high offset can also discard a new message with a lower number.

## What Changes

- Add a bounded, in-memory Telegram inbox around the existing verified connection. Only explicitly settled updates advance confirmation.
- Permit later input to be inspected and settled while holding the oldest outstanding message. Expose a full or changed window to the caller instead of acknowledging unprocessed input.
- Expire confirmation offsets and exercise lower IDs, reconnects, duplicates, malformed entries and stale progress against the existing loopback transport.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `telegram-transport` — polling acknowledgements with one outstanding turn.

## Impact

Changes `packages/kuru-gateway` and the protocol guide. No persistent schema, new dependency, service registration or new credential access. The application will consume this inbox in the Telegram service change.

## Surfaces

- [x] integration — [Telegram Bot API long polling](https://core.telegram.org/bots/api#getupdates) and update retention.
