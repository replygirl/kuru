# Design

## Context

Slack app tokens open sockets for all the app's installations. The local access book keys a Slack installation by workspace and bot user. An event identifier survives rewrapping in a new Socket Mode envelope.

## Goals / Non-Goals

Use the existing message contract and one-shot permission reviewer. The proposed transport delivers public text and can move approved media. Recognition, synthesis, active-driver handoff and scheduling have separate owners or later increments.

## Decisions

- Authenticate the bot with `auth.test` and the app with `apps.connections.open`. Require a matching hello app ID, team and explicit bot authorization on incoming events. Checking only the team would also admit a different bot in that team.
- Share Discord's bounded direct WebSocket handshake. A callback endpoint would need public ingress and a second authentication strategy. Keep Slack's ticket, hello, envelope acknowledgement and disconnect handling within the package.
- Keep socket maintenance independent of model work. Acknowledging before accepting the message could lose work on overflow. Waiting for a slow model before acknowledging every frame would trigger redelivery even for healthy receivers. Use a bounded inbox with close and reconnect on saturation.
- Use exact Slack API destinations and a separate unauthenticated upload request. A client-wide authorization header would send a bot token to an upload endpoint that needs only its own ticket.

## Risks / Trade-offs

- A connection can fail after acknowledgement. Report the local failure and recover only from existing admission evidence. This receiver cannot promise a durable upstream queue.
- Replies can arrive without a positive acknowledgement. Use the checked room, thread and platform message timestamp for text, and the final matching file identity for uploads. An ambiguous outcome cannot trigger a blind second send.

## Operational surface

The existing receiver starts the Slack adapter only when selected or configured. Keep status, interruption and credential rotation per local user. Test support uses synthetic credentials and a loopback address only.

## Integration contract

Use [Socket Mode](https://docs.slack.dev/apis/events-api/using-socket-mode/) and the Slack Web API with the existing HTTP timeouts, bounded responses, no redirects and explicit rate limit handling. Preserve the original event ID through reconnects. Verify private file paths before adding authorization. No plaintext credential, attachment path or socket ticket belongs in a diagnostic.

## Agent behavior

The model receives ordinary admitted content after local authorization and disclosure. Public replies follow the existing visibility and session rules. Only an authorized direct reviewer can act on a pending tool decision.
