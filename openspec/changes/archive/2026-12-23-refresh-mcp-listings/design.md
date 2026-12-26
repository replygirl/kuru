# Design

## Context

The legacy [Streamable HTTP transport](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) permits a standalone listening stream. [MCP tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) declares list changes. Unrelated standalone events are outside the active request's disclosure scope under [SEP-2260](https://modelcontextprotocol.io/seps/2260-Require-Server-requests-to-be-associated-with-Client-requests).

## Goals / Non-Goals

Keep offers current at a bounded safe point, process idle messages without queues and avoid background catalog polling. Resource and prompt surface additions, stateless subscriptions, individual resource updates and elicitation are separate changes. The MCP server is unchanged.

## Decisions

Keep one shared dirty indication per alias and clear it immediately before starting a complete listing. Readers only mark pending state. Refresh once at the next inference boundary through the alias lock. Do not refresh in the middle of parallel proposals or during a held hook. Use exact previous selector membership to splice changes into a live tool offer.

The legacy HTTP listener uses the authenticated endpoint and negotiated session and protocol headers. Isolate its cursor and event-size accounting from active RPC responses. Allow an idle stream to remain silent. Stop on unsupported GET, including a 401, 403 or 404 before any stream was accepted, and back off repeated disconnects. Cancel and join before session teardown. A conflicting or expired session loses admission until a fresh listing succeeds.

## Risks / Trade-offs

An idle server can disappear silently. The next request still validates transport and authorization. A burst of updates is coalesced for the next offer, avoiding a busy loop. Caller loss leaves the existing transport owner responsible for cleanup.

## Integration contract

Run native stdio and isolated HTTP peers, including an independent event stream, quiet and unsupported peers, changed and healthy aliases, malformed notifications, explicit shutdown and header checks. Reuse existing permission and refresh fallback fixtures.

## Operational surface

Provider tools can change only after already-admitted calls settle. User configuration still controls activation and filtering. Observe real provider inputs through scripted inference and capture isolated server exchanges, preserving receipts and hook identity.
