# Proposal

## Why

Kuru accepts a Slack bot and app token but cannot yet receive the person's messages. A working receiver needs to distinguish the intended installation from every other workspace served by the same Slack app.

## What Changes

- Connect to Slack over Socket Mode and verify the app, workspace and installed bot for each event.
- Use the existing receiver for pairing, permissions, session ownership, disclosure, retry and replies in direct messages and threads.
- Bound file downloads and audio uploads, with separate destinations for authenticated downloads and private upload tickets.
- Explain setup and recovery and exercise the actual Slack client and Kuru process on isolated loopback servers.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `messaging-service` — authenticate and deliver Slack messages through the foreground receiver.

## Impact

Affects `kuru-gateway`, the receiver's adapter selection, documentation and native fixtures. Retains the existing access book, two-line secret, platform message identity and local session journal. No new dependency, public listener, credential migration or memory service operation.

## Surfaces

- [x] interactive — setup, pairing, status, one-use review and threaded replies
- [x] deploy — connect one more installed channel from the foreground receiver
- [x] integration — Slack Socket Mode and Web API
- [x] agent-behavior — reuse existing authority and public response rules for Slack turns
