# Proposal

## Why

A steady audio upload can fail simply because the final response takes longer than the client's read allowance. Telegram may give a file another download ID and reports ordinary group reply threads that cannot be targeted as topics. Discord loses a direct message on a temporary room lookup failure and abandons resumable sessions after a few reconnects, even with a growing dispatch sequence. Native certificate loading also runs on the async worker. A busy gateway list can incorrectly report a broken delivery record.

## What Changes

- Keep silence bounds while a bounded audio upload progresses on Telegram, Discord or Slack.
- Check stable Telegram file identity and address only true forum topics.
- Preserve the Discord replay cursor and pending room check across temporary failures. Distinguish expired sessions, media throttling and transient file outages.
- Prepare native socket trust outside async workers. Distinguish a busy local gateway from unreadable delivery history.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Existing messaging and delivery guarantees apply. This repair affects kuru-gateway, gateway CLI diagnostics, protocol documentation and synthetic transport tests. Direct TLS package references use the already resolved workspace versions. There is no new state format, authorization, user setting or listening service.

## Surfaces

- [x] interactive — local status and recovery guidance
- [ ] deploy
- [x] integration — Telegram, Discord and Slack transports
- [ ] agent-behavior
