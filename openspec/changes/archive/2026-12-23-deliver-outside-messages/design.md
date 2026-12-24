# Design

## Context

See the served tool spec. Actor histories are session scoped. Raw protocol request IDs can repeat on different connections. The private memory service already supports exclusive drivers and a checkpoint with messages and keyed values in one revision.

## Goals / Non-Goals

Use the existing session and routing boundaries. Delivery does not start the inference loop, create a public answer, perform shared-store writes or add a new storage protocol.

## Decisions

- Accept a stable delivery ID for retries. When the caller omits a conversation, bind that delivery to a reproducible, distinct MCP conversation. Returning a fresh random handle only in the reply would lose the recovery key on disconnect.
- Retain private mail as a typed peer envelope with an outside sender and an explicit display label. Project it as untrusted input to the recipient. Sending it as an ordinary person prompt would expose it to the rest of the pool.
- Commit the private message and a scoped delivery journal entry in one session checkpoint under the active driver. A separate marker before or after the append would admit false success or duplicates. On a failed exchange reconcile the existing write and require exact evidence.

## Risks / Trade-offs

- A client can claim any name. Bound and quote it as data, keep it out of the evaluator and return no message content in the public receipt.
- A later session can be busy, removed or archived. Apply the existing admission checks. Resolve a new delivery against current membership and reject ambiguous or inactive names.
- A lost reply can keep the outcome unknown. Withhold acknowledgement and require a retry with the same fields. Never issue a second append as an error handler.

## Operational surface

The existing `kuru mcp serve` command runs as a child of the client on the user's machine, one bounded call at a time. It uses the same native builds, local private storage service and version negotiation. It opens no network listener and needs no container or provider credential for delivery. A later question has its normal provider requirements.

## Integration contract

Support the [MCP stateless schema](https://modelcontextprotocol.io/specification/2026-07-28/schema) and [initialized channels](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle). Use the validated client information for that request or channel. Both clients send `recipient`, `message`, `delivery_id` and an optional `session`. Only memory setup, driver acquisition, routing and checked private delivery follow authorization. A returned session ID works with `ask_pool`.
