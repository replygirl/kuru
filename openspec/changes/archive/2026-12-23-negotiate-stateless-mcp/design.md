## Context

The client retains one checked transport per admitted alias. Stdio serializes requests on an owned worker. HTTP resumes legacy SSE exchanges only with a committed cursor. Both currently assume an initialization reply.

## Goals / Non-Goals

Add modern negotiation, ordinary calls, content requests, required headers and exact transport cancellation. Preserve all prior versions and authority. Leave modern subscriptions and requests for user input to their planned follow-ups. Do not add a selector, SDK, endpoint, remote access or credential source.

## Decisions

- Probe with [discovery](https://modelcontextprotocol.io/specification/2026-07-28/server/discover) and isolate [revision choice](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning) from the configured permission and OAuth identity. Keep the choice for the active worker or endpoint. A failed choice forces a fresh check before reusing that route.
- Preserve the existing request budget and owned worker. Use an independent probe ID. Recognize an incompatible reply without trusting server text. Only version-shaped names are suitable for public diagnostics.
- Detect invalid header annotations before publishing a tool route. Check exact paths, type, token and case-insensitive uniqueness. Keep parameter values local to the outgoing request. Preserve the existing transport shape for handshake peers.
- Keep the dispatch outcome uncertain on response loss. Never use a new POST or a session resume to recover stateless calls.

## Risks / Trade-offs

Legacy servers can ignore discovery. Use the existing advancing-read idle bound, with a controlled clock in tests. Session-specific recovery does not extend to stateless streams. Invalid tools must not keep an older route executable. Error text, metadata and arguments can carry secrets.

## Integration contract

Honor [stdio probing and cancellation](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio) and the [Streamable HTTP binding](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http). Test both native transports with strict recorded peers. Confirm modern requests, old handshakes, no fallback after a modern rejection, exact headers and effect uncertainty. Existing legacy fixture scripts record the compatibility probe separately.
