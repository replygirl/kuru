## MODIFIED Requirements

### Requirement: Explicit projections without new product surfaces

Kuru SHALL derive answers and CLI and TUI text from intended text blocks while preserving joining, final-answer authority and TurnOutput fields. Raw or encrypted reasoning MUST NOT enter message blocks, public transcripts, semantic events or export. Only the private continuation may retain encrypted items. Unsupported input MUST fail before HTTP. Image blocks MAY carry verified pixels to subscription requests. No block SHALL fetch remote media automatically.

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
