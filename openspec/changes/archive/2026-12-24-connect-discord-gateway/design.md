# Design

## Context

The messaging adapter already checks addressed groups, verified private conversations, message identity, safe reply chunks and outcomes. Discord delivers events on a persistent socket while messages and files use HTTP.

## Goals / Non-Goals

Keep a single bot session responsive during local work. Leave permission decisions, local persistence, turn execution and command routing in the existing gateway layers. Large deployments that require multiple shards are outside this change.

## Decisions

- A single owned reader handles [Discord Gateway](https://docs.discord.com/developers/events/gateway) control events and a bounded inbox. Polling only from the turn loop would miss acknowledgements during long turns. Backpressure can disconnect and resume from a retained sequence without accumulating unbounded messages.
- Use the existing HTTP boundary for [API v10](https://docs.discord.com/developers/reference) and an exact pinned WebSocket client for protocol framing. A second bot framework would duplicate the adapter and delivery policy. Authenticate API calls explicitly, so CDN requests never inherit the authorization header.
- Check the private channel response before passing the event to the adapter. An absent guild identifier alone cannot distinguish a group DM.
- Use only direct and guild message intents. A bot receives direct messages and explicit mentions without the privileged message-content intent. The existing adapter checks the leading address.
- Resolve [message send](https://docs.discord.com/developers/resources/message) outcomes from HTTP status and the destination. A lost acknowledgement cannot safely trigger a fresh POST.

## Risks / Trade-offs

- A slow consumer can exceed the replay window. Bound the queue, surface an unavailable session and let the owner handle a fresh connection.
- Redirects, remote errors and signed URLs can reveal credentials. Restrict endpoints, use fixed errors and allow loopback only in test builds.
- A disconnected worker can outlive the receiver. Retain its handle and stop it when the inbox closes.

## Operational surface

The client opens outbound connections only. No new listener, bot token in configuration, native service or background daemon is required. Tests use synthetic credentials and a loopback listener.

## Integration contract

The [Gateway event reference](https://docs.discord.com/developers/events/gateway-events) defines the session and heartbeat fields. Respect [close codes](https://docs.discord.com/developers/topics/opcodes-and-status-codes) and [request rate limits](https://docs.discord.com/developers/topics/rate-limits). One connected installation owns its identity and its media references.
