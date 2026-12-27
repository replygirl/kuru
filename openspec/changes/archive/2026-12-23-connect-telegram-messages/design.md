# Design

## Context

The package already recognizes a verified Telegram identity, maps messages to immutable delivery coordinates and checks reply envelopes. Local storage and trust, the choice to fetch a file and the session driver remain with the launcher.

## Goals / Non-Goals

Provide a reusable outward-only connection with explicit progress and outcome boundaries. This step neither stores credentials nor chooses recipients. It does not start a background loop, interpret commands, authorize media, transcribe speech or synthesize an audio reply.

## Decisions

- Give a connected installation one reusable HTTP client. Production uses a fixed HTTPS origin with redirects and automatic retries disabled. A test-only constructor accepts an isolated loopback fixture. Making arbitrary origins configurable would expose bot credentials to a caller-selected host.
- Request small, ordered long-poll batches. Return the next offset and decoded event for each update. Advancing a cursor internally as soon as the response arrives could acknowledge work the caller has yet to accept. Edits and unrelated frames still have an update ID. Invalid message bodies remain distinguishable from ignored messages.
- Validate metadata and exact path components before requesting a file. A server-provided URL or a joined untrusted path would let a response choose a new origin. Bound the declared length and accumulated chunks, including when there is no length. Keep media separate from message text.
- Use the existing HTTP library for multipart transfers and binary-safe boundaries. Supply only a fixed name and the caller's bytes. One result per publication lets the launcher distinguish an explicitly rejected chunk from a lost acknowledgement. Repeating a whole reply after part two fails could deliver part one twice.

## Risks / Trade-offs

- Telegram places a token inside the request URL → keep the token out of public types and diagnostics, redact low-level errors, never propagate request or response bodies and reject unsafe path syntax.
- A malformed update can block progress → preserve ordered offsets for individually malformed messages. A malformed outer envelope cannot establish trustworthy progress.
- A body stalls or exceeds its budget → enforce separate connect and read-silence bounds, account for server long-poll time and check all lengths before appending.
- Production endpoint access in tests → use invented fixture values, a fixture-only loopback route and bounded test waits. Never read a native credential during these tests.

## Operational surface

The transport initiates requests only for connection, polling, individual sends and explicitly requested file transfers. No extra application, proxy service or listener is required. The caller controls backoff and cancellation. Build inputs use locked workspace dependencies and the ordinary package tasks.

## Integration contract

Use the [Telegram Bot API](https://core.telegram.org/bots/api) methods `getMe`, `getUpdates`, `sendMessage`, `getFile` and `sendDocument`. Match chat and topic on acknowledgment. Test with an in-process fixture using the same request pipeline as production. Requests carrying file references never accept an arbitrary download URL. Failures carry stable local categories, without nested transport diagnostics.
