# Design

## Context

The transports already implement authenticated identity, bounded delivery, attachment checks and platform-specific retry behavior. Telegram acknowledges an earlier row when a later poll advances its offset. Discord pushes messages through a bounded queue and may need to verify a private room before releasing a message.

## Goals / Non-Goals

Keep wire formats inside `kuru-gateway` and keep one implementation of the local policy in the foreground receiver. Preserve the selected profile, public projection, journal and native credentials. No change to the memory service, conversation model or live-driver protocol.

## Decisions

- Add a closed connected-adapter interface with a corresponding inbox and opaque receipt. Treating a Discord sequence as a Telegram offset would let an approval accidentally acknowledge the wrong request. The selected inbox settles the supplied receipt according to its own protocol.
- Run one future per configured account under one receiver lock and cancellation token. A sequential connection loop would wait forever on the first healthy account. Join the futures at shutdown so the session owner can finish cleanup.
- Keep the short local state updates serialized and recheck pinned handles. A network-wide lock would prevent revocation and make an outage block the other platform. Keep one private status record per adapter and initialize it before taking the live lock.
- Recheck an idle approver independently of incoming socket data. Waiting only for an answer would strand a question if the person revoked a silent approver. A check interval must not expire an otherwise valid question.

## Risks / Trade-offs

- A disconnected transport can lose an event before application admission. Surface the degraded connection and allow only an exact journaled retry after admission.
- Native credential storage can be unavailable. Keep the pipe path separate and forbid a fallback to a different credential, bot or platform.

## Operational surface

A foreground command owns the receiver until interrupted. Status uses local state and a held lock. Replacing credentials requires stopping it. Test-only endpoints require loopback addresses and fixed synthetic tokens and never select installed credentials.

## Integration contract

Keep [Discord authentication and resume](https://docs.discord.com/developers/events/gateway) in the existing adapter. The app sees typed inbound content, a settlement receipt and checked delivery outcomes. Preserve the media methods for the speech integration.

## Agent behavior

Reuse the same messaging service route and one-use policy for both adapters. A platform signal has no model or grant authority. Use the original sender's binding and the authenticated installation when reserving work and again when returning the reply.
