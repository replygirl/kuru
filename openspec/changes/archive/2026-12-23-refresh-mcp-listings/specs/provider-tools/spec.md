## ADDED Requirements

### Requirement: Coalesced MCP list notifications

Kuru SHALL observe configured MCP tool-list changes on active stdio and HTTP streams and between calls. It MUST keep bounded per-alias change state, independent of active call progress and receipts. A negotiated Streamable HTTP session offering change notifications SHALL own an independently cancellable listening stream.

#### Scenario: Notifications arrive without an active request

- **WHEN** an initialized stdio worker or a negotiated HTTP listener receives many list-change notifications
- **THEN** Kuru records one pending refresh for that alias without retaining notification bodies, renewing a call's progress, altering receipts or exposing a workspace
- **AND** a method carrying a request ID cannot act as a change notification

#### Scenario: A standing stream disconnects or is unavailable

- **WHEN** a legacy Streamable HTTP server rejects standalone GET with 405, disconnects immediately or sends a resumable event ID
- **THEN** Kuru avoids retry loops, keeps its listening cursor separate from request cursors, respects retry pacing and never replays the originating tool call
- **AND** a 401, 403 or 404 before the session has accepted a listening stream only ends listening and keeps the published routes, while the same answers to a later reconnect revoke them
- **AND** session expiry prevents further use of its routes, and shutdown cancels and joins the listener before any session DELETE

#### Scenario: A peer has no negotiated listening stream

- **WHEN** a configured alias is disabled, lacks an advertised list-change capability or negotiates a revision without the legacy HTTP listening contract
- **THEN** the client makes no standing GET for that alias
