# web-fetch Specification

## Purpose
Define Kuru's permission-gated public HTTP(S) fetch capability, including connection-time destination validation, bounded untrusted content handling, and credential-independent result projection.

## Requirements

### Requirement: Connection-validated public HTTP(S) fetch

The application SHALL expose a permission-gated `web_fetch` operation only for absolute HTTP(S) URLs with no embedded credentials.

#### Scenario: Connect to an HTTP destination
- **WHEN** the fetch tool resolves a target or follows a redirect
- **THEN** It MUST validate each destination at actual connection time and each redirect target before use, rejecting loopback, private, link-local, multicast, unspecified, and IPv4-mapped IPv6 addresses. A DNS answer observed during URL parsing or preflight SHALL NOT authorize a later resolver result or connection.
- **AND** Redirects MUST remain HTTP(S), be revalidated independently, and stop at a fixed bounded hop count. Internal-network access is unavailable unless an explicit future permission-bound policy specifies it.

#### Scenario: Redirect changes address class
- **WHEN** a public HTTPS origin redirects to a loopback, private, link-local, multicast, unspecified, or IPv4-mapped IPv6 destination
- **THEN** Kuru rejects the redirect before sending a request to that destination and returns no fetched body.

#### Scenario: DNS rebinds after validation
- **WHEN** a hostname's connection-time resolution differs from its earlier checked DNS answer and includes a prohibited address
- **THEN** Kuru refuses the connection without relying on the earlier answer.

#### Scenario: Unsupported or credential-bearing destination
- **WHEN** a tool request supplies a non-HTTP(S) URL, a relative URL, or URL userinfo
- **THEN** Kuru rejects it before DNS resolution or network dispatch.

### Requirement: Bounded untrusted web content

`web_fetch` SHALL bound stalled resolution, connection setup and response reads, redirect count, compressed and decompressed bytes and model-facing content with documented limits. It MUST stream progressing responses without a fixed total duration, stop stalled or hostile responses, report truncation or omission truthfully and preserve redaction for errors and retained results.

#### Scenario: Hostile compressed response
- **WHEN** a response expands beyond the decompressed-byte limit or crosses the compressed-input limit
- **THEN** Kuru stops reading, returns a bounded result or fixed failure according to the documented limit, and retains no unbounded body.

#### Scenario: Slow response or cancellation
- **WHEN** resolution, connection or a response stalls beyond its inactivity limit or the admitted tool call is cancelled
- **THEN** Kuru closes the request within its bounded cleanup path and publishes one cancelled or timed-out tool outcome without a later body.

#### Scenario: Progressing public response
- **WHEN** each HTTP read progresses inside the silence interval while the complete bounded response takes longer
- **THEN** the tool returns the validated response without expiring the overall operation.

#### Scenario: Fetched content resembles instructions
- **WHEN** a successful fetched document contains text that asks the actor to disclose data, change tools, or bypass permissions
- **THEN** the document is delivered only as untrusted tool content and does not alter Kuru authority or dispatch.
- **AND** fetched bytes and rendered text cannot add instructions, permissions, tool roots, provider routes or workspace authority.

#### Scenario: A fetch crosses origins
- **WHEN** a redirect points to another permitted public origin
- **THEN** the fetch client never forwards provider, MCP or unrelated configured credentials across origins.
