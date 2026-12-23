# Spec Delta

## MODIFIED Requirements

### Requirement: Provider-free bounded durable notes view

The runtime SHALL provide a public read-only `NotesView` for the selected live mode and identity using its validated active notes location. It SHALL contain the resolved `Mode`, canonical identity ID, chronologically ordered durable note messages, the requested limit, and a `truncated` boolean. The reader SHALL NOT construct or save a `Harness`, start a provider, grant tools, construct prompts, or read a candidate or historical revision view.

#### Scenario: Notes remain separate from peer conversation
- **WHEN** an isolated live store contains different markers in an identity
  conversation namespace and its `/notes` namespace
- **THEN** the notes view returns only the note marker and its preserved
  role/content, with neither marker introduced into provider input or a prompt

#### Scenario: Bounded result reports omitted older notes
- **WHEN** an identity has more notes than a valid requested limit
- **THEN** the reader obtains one additional bounded row, returns the newest
  requested number in chronological order, and sets `truncated` to true

#### Scenario: Complete bounded result remains explicit
- **WHEN** an identity has no more notes than a valid requested limit
- **THEN** the reader returns those notes in chronological order and sets
  `truncated` to false

#### Scenario: Live scope and read-only behavior

- **WHEN** a candidate view or a selected mode with no persisted topology is supplied
- **THEN** the reader rejects the request without seeding built-in identities or creating state.

#### Scenario: Layout-aware inspection

- **WHEN** a retained identity has an alternate active notes location
- **THEN** the reader selects only those notes and leaves the history and descriptor unchanged.
- **AND** the reference layout still resolves `{scope}/{mode}/identity/{id}/notes`.
