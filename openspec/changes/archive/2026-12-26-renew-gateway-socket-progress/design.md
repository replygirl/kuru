# Design

## Context

A WebSocket upgrade, the first service message and later reads are distinct operations. Their progress is visible to the existing Tokio socket owner. A fixed limit across the entire exchange can discard progress.

## Goals / Non-Goals

Observe useful transfer progress without a second connection or a new timer task. Keep service heartbeat deadlines and application permissions unchanged.

## Decisions

Use the existing asynchronous transport for both adapters. Treat a successful TCP connect as the start of the upgrade, and an accepted upgrade as the start of the greeting. Expire a silent transfer. End a greeting that supplies only control frames. Preserve frame and message limits.

## Integration contract

The Rust gateway owns one connection to the validated Slack ticket or Discord host. Only loopback fixtures use plain WebSocket. Exercise fragmented protocol greetings and existing delivery and recovery flows through the current adapters. Ticket handling, identifiers, request and response shapes, application IDs, authorization and receipts remain unchanged.

## Risks / Trade-offs

A slow peer can send bytes over a long period. Existing size bounds and the caller's ability to cancel still apply. Heartbeats retain service-defined scheduling. No connection is retried by the transport.
