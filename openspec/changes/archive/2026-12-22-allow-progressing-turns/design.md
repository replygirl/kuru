# Design

## Context

The HTTP client, request builder and provider operation each extend a deadline through response consumption. Runtime model calls and inbound HTTP handlers also impose elapsed-time limits. A2A handlers borrow the harness for the duration of the request.

## Goals / Non-Goals

Keep startup and retry checks before an accepted stream. Preserve the 300-second silence rules, accounting and the existing answer boundary. No new timer setting, transport, task protocol or turn queue.

## Decisions

- Bound the request through successful response headers. A whole-body HTTP timer would still interrupt an active stream even with runtime timers removed. Use the established stream reader and provider-event watcher thereafter.
- Let admission wait inside the handler. When admitted, give a task the existing harness guard for exactly one controlled turn. A dropped handler signals cancellation. Dropping the controlled future itself could interrupt settlement, and spawning before admission would keep abandoned requests queued.
- Pass the service shutdown signal to handlers. A graceful stop cancels pending turns so an active stream cannot keep shutdown waiting indefinitely.

## Risks / Trade-offs

A progressing response can last longer. Existing finite send, wire, context and usage bounds still apply. A shutdown or abandoned caller can race a committed answer. Retain the existing controlled-turn decision and distinguish actual cleanup from a timer firing.

## Operational surface

The same loopback service accepts the same authenticated requests. The provider and A2A references explain startup, silence, failure and cancellation behavior.

## Integration contract

Catalog timeouts, provider replay and credential rotation rules stay unchanged. The provider observes events once. A2A releases its harness only after settlement, keeping the existing answer and uncertain-operation rules.
