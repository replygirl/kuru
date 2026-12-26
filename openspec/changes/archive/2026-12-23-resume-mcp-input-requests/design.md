# Design

## Context

Handshake peers send JSON-RPC requests while an exchange is in progress. The 2026-07-28 revision carries keyed questions in completed transport results. Kuru already has an operation-specific channel and a private form and URL reviewer.

## Goals / Non-Goals

Keep question sets, state and responses inside one admitted operation. Share existing validation and explicit consent. Preserve no-replay and current authority. Exclude sampling, roots, arbitrary messages, automatic retries, new configuration, gateway delegation and new stores.

## Decisions

1. Continue in the connector under the original alias lock. Restarting an actor invocation would duplicate hooks and allow changed authority or arguments into the continuation.
2. Preflight the whole bounded question set and require explicit acceptance of every response. Sending partial responses could execute a request the user declined. Skip optional state-only retries because they lack an affirmative input.
3. Reuse the existing foreground question sender, separately from permission checks. An application-wide responder could reach a different driver or leak a response across operations.
4. Treat each continuation as an independent wire request. Its progress token and cancellation identify only the active frame. Human review happens between frames, with the existing ownership and cancellation checks still active.

## Risks / Trade-offs

One slow reviewer holds this alias until completion or cancellation. A finite question count limits repeated input. The ordinary headless path needs no retained copy of arguments. Private state and answers stay only in the connector until the next frame. Failure details stay generic.

## Integration contract

Follow the [multi round-trip request pattern](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/mrtr) and [elicitation contract](https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation). Only tools/call, resources/read and prompts/get with a live local question channel advertise form and URL capability. A continuation copies the original parameters and checked headers, carries a fresh request ID and echoes only current responses and optional requestState. Legacy negotiation and HTTP transport recovery remain unchanged.

## Operational surface

The terminal identifies the requesting server. A person can edit, decline or dismiss the bounded form or review the full HTTPS link before desktop handoff. The same controls apply while preparing a selection. No question appears for an attached relay or headless command. Withdrawing an incomplete selection submits no content.
