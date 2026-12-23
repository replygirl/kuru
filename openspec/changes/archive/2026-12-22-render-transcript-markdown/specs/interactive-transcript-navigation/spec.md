# Spec Delta

## ADDED Requirements

### Requirement: Source-aware conversation formatting

The TUI SHALL render user messages, replies and drafts with one width-aware
layout for headings, quotes, rules, task boxes, nested ordered and unordered
lists, pipe tables, links, bold, italics, strikethrough and inline, indented
or fenced code. It MUST preserve line breaks, numbering, escapes, identifiers,
file globs, unmatched markers, literal application and tool output, history,
export and headless text. Structure MUST remain readable without color.

#### Scenario: Mixed lists and inline styles
- **WHEN** an ordered item contains a nested task list and emphasized or quoted text wraps at a narrow width
- **THEN** its number, indentation, checkbox and attachment of continuations remain visible, and styled text preserves inline code literally.

#### Scenario: Tables reflow without losing a match
- **WHEN** a reader pages, searches or resizes across a long table or list
- **THEN** height, visible rows and source matches agree with a fresh layout at that width, including consumed markers, and table cells wrap in columns or stack with header labels without truncation. Long headers may use a complete numbered legend to bound repeated work.

#### Scenario: Partial draft
- **WHEN** a speaker streams an incomplete marker, a code fence and a table in fragments
- **THEN** incomplete constructs remain readable, an established open fence styles code before closing, partial rows cannot resize preceding columns, and a truncated prefix never requires inventing an unseen opening.

#### Scenario: Terminal-only styling
- **WHEN** the same turn is viewed in the terminal, in a session export and through headless output
- **THEN** only the terminal formats the conversation, and its own help, configuration, status, errors, notices and tool data stay literal.

### Requirement: Safe terminal hyperlinks

The TUI SHALL make a label clickable only on a recognized directly attached
terminal for a validated HTTP or HTTPS destination. Multiplexed or unknown
terminals and unsafe or misleading links MUST show the destination in text,
avoiding duplication of a matching label. Message content SHALL NOT write
terminal control sequences.

#### Scenario: Safe label
- **WHEN** a message links a label to a normal HTTPS URL
- **THEN** a recognized direct terminal receives a bounded hyperlink around the label and an unknown or multiplexed terminal shows the URL beside it.

#### Scenario: Untrusted label or target
- **WHEN** a label names another address, or the target uses an unsupported scheme or contains controls
- **THEN** the link stays inert and its sanitized content remains visible.
