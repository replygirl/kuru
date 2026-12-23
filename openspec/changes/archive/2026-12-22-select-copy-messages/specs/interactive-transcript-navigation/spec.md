# Spec Delta

## ADDED Requirements

### Requirement: Select public messages and operate visible targets

A primary click SHALL select a public text message, toggle a card header or
place the caret at a grapheme boundary according to the visible layout.
Keyboard selection SHALL reach the same messages across bounded public pages.
The selection MUST remain visible without animation or color. These controls
MUST preserve draft text and modal ownership.

#### Scenario: Wrapped message, card and composer

- **WHEN** a person scrolls or resizes and clicks a message, card header or composer
- **THEN** the current rows determine the selected message, toggled call or caret position. Card bodies and notices do not select an adjacent message.

#### Scenario: Older public page

- **WHEN** the person navigates beyond the oldest retained text message and back with the keyboard
- **THEN** the previous and next eligible messages come into view with stable source identities. Stale or unavailable pages cannot replace a selection with an unrelated message.

#### Scenario: Prompt ownership

- **WHEN** a permission, instruction or picker overlay owns the screen
- **THEN** clicks cannot answer it or change the underlying draft or transcript selection.

### Requirement: Copy only original public text on request

On an explicit copy request the app SHALL send the selected public message or,
without a selection, the latest settled public reply as one bounded terminal
clipboard write. It MUST use original text, exclude private, tool, provisional
and notice content, and never read the clipboard. Feedback SHALL report only
observable delivery. An oversized message MUST be refused before writing with
a visible route to export.

#### Scenario: Formatting and identity

- **WHEN** a reply contains wide characters, Markdown or code and its speaker uses a reserved display name
- **THEN** the terminal receives its original bytes without wrapping, styling, metadata or role labels.

#### Scenario: Unavailable or changed content

- **WHEN** the only visible content is a draft, notice or tool output, or a selected body has changed before verification
- **THEN** no such content is sent. A missing selection cannot silently copy a different message.

### Requirement: Release and reacquire mouse capture

The terminal SHALL support explicit release for native selection and recapture.
It MUST indicate release for its duration, ignore application mouse actions
while released and restore terminal modes on exit and error.

#### Scenario: Native selection and return

- **WHEN** the user releases capture, resizes, retakes capture and exits
- **THEN** the release indicator survives resize, mouse controls resume after recapture and the terminal is restored.
