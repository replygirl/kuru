# Design

## Context

The HTTP client already disables redirects. Each alias serializes its catalog, calls, logout and close with one state lock. Its transport owns the header snapshot and negotiated session. URL parsing canonicalizes an explicit default port, which changes an OAuth client identifier during later comparisons.

## Goals / Non-Goals

Keep recovery inside the existing operation and admission guard. Leave the per-request deadline, discovery filters, permissions, STDIO, unsolicited streams and stateless transport revision alone. Kuru neither hosts nor fetches the operator's client document.

## Decisions

- Keep the SSE decoder and budget per RPC. Commit IDs only at complete event boundaries, discard unfinished lines at disconnect and wait for the last valid retry interval inside the request future. A background listener would outlive the caller and a fresh decoder per GET would lose accounting.
- Treat only HTTP 404 with a sent session ID as typed expiry. Retire the expired ID and rebuild through one fresh discovery under the same alias lock. Recheck a queued call's original route under that lock. Blind transport retries could replay effects or publish a partial catalog.
- Check the original metadata string at each credential boundary. Re-serializing a parsed URL loses meaningful spelling. Reserve `Last-Event-ID` wherever static headers are admitted so a configured value cannot override or duplicate a server cursor.

## Risks / Trade-offs

- [Disconnected body after a partial frame] → Advance only at an event boundary and keep one response byte ledger.
- [Stalled polling] → Stop after three consecutive GETs without a new resume cursor. Retain only cursors actually used for this response, each already charged to its byte budget. Use the server delay and the caller's cancellation boundary.
- [Expired identity or failed rebuild] → Keep stale metadata non-callable and never repeat the failed tool call.

## Integration contract

Use [MCP Streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) and [event-stream parsing](https://html.spec.whatwg.org/multipage/server-sent-events.html) on the negotiated transport. Follow the existing [MCP authorization](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization) path with exact [client identifier comparison](https://datatracker.ietf.org/doc/html/draft-ietf-oauth-client-id-metadata-document#section-3) and the [native-app loopback port rule](https://www.rfc-editor.org/rfc/rfc8252#section-7.3).

## Operational surface

Fresh discovery remains the fallback for unrecoverable failures. Deployment, credential storage format and runtime topology are unchanged.
