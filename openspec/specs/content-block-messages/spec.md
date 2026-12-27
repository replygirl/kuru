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

### Requirement: Preserve MCP identity on the admitted tool use

The runtime SHALL capture optional MCP identity on the stored tool use from the checked offer, ignoring conflicting or unsolicited labels. Historical tools without labels SHALL remain readable and provider input SHALL omit this metadata.

#### Scenario: A completion claims another server

- **WHEN** a provider completion includes a fabricated alias on a known MCP name and on a native name
- **THEN** only the checked MCP entry supplies a label for the recorded use.

### Requirement: Images follow admitted user content

A locally admitted turn SHALL carry its prepared images as ordered blocks of the user message. The runtime SHALL deliver them only to actors whose selected context includes that message. Rewriting user text SHALL retain its images. Kuru SHALL keep image bytes out of prompt text, debug displays, traces, control events and turn summaries.

#### Scenario: Selective flow with a rewritten prompt

- **WHEN** a hook rewrites the text of a local image turn and the mode selects only some parts
- **THEN** each part receiving the rewritten user message sees the actual ordered images, and the omitted part receives no copy

#### Scenario: Later actor reads selected history

- **WHEN** a later request is allowed to see the public user entry but has no private copy
- **THEN** the image reaches the request as visual input and no textual instruction embeds its encoded bytes

### Requirement: Checked local image attachments

Kuru SHALL authorize each explicit project-relative image under the same file-read rules, retained root and regular-file checks as ordinary reads. It SHALL bound bytes before decoding one file at a time through the shared image preparation path and report any reduction. Selected pixels SHALL come from the reviewed capture. An ordinary mention, pasted path, prompt or tool output SHALL NOT cause an attachment read.

#### Scenario: File authority changes during review

- **WHEN** a file-read decision is denied, requires unavailable review, or its authorized target or workspace changes before capture
- **THEN** Kuru refuses the selection and withholds the file contents

#### Scenario: Content and dimensions

- **WHEN** a person selects image data under an unrelated filename extension
- **THEN** Kuru identifies it by content, reports original and reduced dimensions when scaled and refuses unsupported, animated, invalid or over-limit input

### Requirement: Keep image results with their invoking part

A successful actor image read SHALL associate the checked image with its own typed tool result in the private history and on the matching model continuation. The ordinary textual result SHALL pass through the tool host's redaction boundary. Kuru MUST NOT include pixels in tool cards, hooks, plain command output, public observations or another part's context.

#### Scenario: Later continuation

- **WHEN** a provider requests an image and follows up on the admitted call ID
- **THEN** its private tool result contains a successful receipt and the matching image, and any later selected history preserves those blocks

#### Scenario: Untrusted apparent image data

- **WHEN** another tool returns an apparent image or the model embeds pixel-like data in its arguments
- **THEN** this creates no typed image tool result and grants no authority to read a file

### Requirement: Prepare clipboard images with the attachment codec

Kuru SHALL apply existing image safety, scaling, draft, context and provider limits to clipboard input. Native bitmap interchange SHALL be confined to its platform source.

#### Scenario: Encoded transfer

- **WHEN** a selected clipboard supplies encoded file bytes
- **THEN** the file size, signature, still-image and decoding checks apply before admission

#### Scenario: Native bitmap

- **WHEN** the selected clipboard supplies a native bitmap
- **THEN** Kuru bounds the native representation, dimensions and decoded allocation, then uses the same orientation, proportional scaling and normalized PNG output as file input
- **AND** a file of a clipboard-only type still fails file selection

#### Scenario: Invalid and repeated input

- **WHEN** an image fails validation or adding it would exceed the draft budget
- **THEN** the selection fails without adding any bytes, and diagnostics contain no clipboard body
