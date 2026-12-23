# Spec Delta

## MODIFIED Requirements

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
