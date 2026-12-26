# Design

## Context

A Discord gateway connection may be paused by a full inbox. A private message may be waiting for its room to be verified. Neither state authorizes a new conversation.

## Goals / Non-Goals

Keep each pending message private until verified. Preserve only the current in-memory session. No persisted gateway token, broader authorization, or implicit retry of an outbound send.

## Decisions

Retain the verified session through transient failures and reset backoff when a dispatch advances the sequence. Report definitive expiry separately. Keep retryable room failures pending. Prepare native TLS roots off the receiving task, share the configuration for reconnects, and retain strict URL checks. Bound audio transfer by lack of progress.

## Risks / Trade-offs

The server can still expire a session during an outage. Test a definite expiry as well as continued resume and repeated backpressure. Dropping the inbox must still terminate its worker.

## Integration contract

The gateway adapter owns the Discord Gateway v10 and HTTPS endpoints. Local TCP fixtures replace only the transport endpoint and use the same frames, room responses and bounded media bodies. The existing numeric Discord room IDs and gateway sequence remain unchanged. The caller can inspect whether the inbox is disconnected, distinguish expiry from a temporary failure, and decide when to reconnect. No on-disk schema change.

## Operational surface

The public adapter reports session expiry separately from malformed frames. A retryable room failure is safe to check again on the same inbox. Use isolated socket and HTTP fixtures without live credentials.
