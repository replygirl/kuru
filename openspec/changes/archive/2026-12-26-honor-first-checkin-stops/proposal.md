# Proposal

## Why

An authorized account can stop a check-in even if its first message in that room is the stop itself. A cold Telegram wake-up accepts only previously disclosed bindings, so it can deliver a check-in after the person asked it to stop.

## What Changes

Evaluate pending withdrawals against the same account, installation, room and delivery evidence used by the live inbox. Permit an authorized first stop without acknowledging the update, creating a binding or authorizing a turn. Keep `off all` restricted to an owner's account.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The gateway access and check-in rules, the application’s held reply handling, and isolated policy and wake-up fixtures change. The existing scheduled-check-ins contract already requires honoring authorized pending stops. Storage and provider settings are unchanged.

## Surfaces

- [x] interactive — Telegram stop requests
- [ ] deploy
- [x] integration — held replies from the Telegram inbox
- [ ] agent-behavior
