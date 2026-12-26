# content-block-messages Specification

## Purpose

Provide one ordered, typed representation of conversation content across
providers, runtime and durable memory, preserving tool identities, explicit
usage observations and supported legacy history without confusing structured
records with ordinary text.

## Requirements

### Requirement: Canonical ordered message content

Messages and completions SHALL have a single canonical ordered content-block
representation for text, tool use, tool result, reasoning summaries, images and
cache boundaries.

#### Scenario: Carry message blocks across boundaries
- **WHEN** the harness stores, reads or forwards ordered message content
- **THEN** Tool IDs, JSON arguments/results and content order MUST survive
  serialization. Roles and stop-reason strings MUST preserve unfamiliar values. Completion usage MUST distinguish absent observations from observed zero and
  represent input/output totals plus cached-input and reasoning-output components.
- **AND** Text and tool-call convenience accessors MUST derive from those canonical blocks
  rather than maintain independent mutable copies. Unsupported block tags MUST
  fail explicitly instead of disappearing or falling back to text.

#### Scenario: Mixed content round trip

- **WHEN** a message or completion containing supported interleaved blocks and metadata is serialized and decoded
- **THEN** its block order, call identities, values, metadata and absent-versus-zero usage are preserved.

#### Scenario: Legacy message object

- **WHEN** a supported legacy message object contains a role and string content, including JSON-looking text
- **THEN** it decodes to that role and an exact text block without interpreting the string as structured content.

### Requirement: Explicit projections without new product surfaces

Kuru SHALL derive answers and CLI and TUI text from intended text blocks while preserving joining, final-answer authority and TurnOutput fields. Raw or encrypted reasoning MUST NOT enter durable history, public transcripts, semantic events or export. Unsupported input MUST fail before HTTP. Image blocks MAY carry verified pixels to subscription requests. No block SHALL fetch remote media automatically.

#### Scenario: Unsupported request media

- **WHEN** an image is offered to the API-key or demo route, a cache boundary is supplied, or an image cannot be represented safely
- **THEN** the request fails before dispatch without dropping a block or automatically fetching media

#### Scenario: Text answer and retry

- **WHEN** a text turn completes and its completed turn ID is retried
- **THEN** the same final answer and existing JSON fields are returned without another dispatch or transcript insert

#### Scenario: Transient visible summary

- **WHEN** the selected speaking request supplies a visible summary
- **THEN** it may appear in the live preview but new durable assistant history, semantic events, final turn output and replay do not acquire it

#### Scenario: Block projections

- **WHEN** Kuru inspects or exports an ordered message with image or structured blocks
- **THEN** it identifies those blocks explicitly and never presents their encoded data as ordinary prose

### Requirement: Preserve MCP identity on the admitted tool use

The runtime SHALL capture optional MCP identity on the stored tool use from the checked offer, ignoring conflicting or unsolicited labels. Historical tools without labels SHALL remain readable and provider input SHALL omit this metadata.

#### Scenario: A completion claims another server

- **WHEN** a provider completion includes a fabricated alias on a known MCP name and on a native name
- **THEN** only the checked MCP entry supplies a label for the recorded use.
