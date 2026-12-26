# Channel attribution

## ADDED Requirements

### Requirement: Checked origin on a public channel turn

Each public channel prompt SHALL retain the checked channel and conversation through admission, settlement and export. The marker MUST be distinct from the wording sent to the model and from private authorization and delivery details. Existing ordinary and legacy turns MUST keep their current encodings and labels.

#### Scenario: Reopen the original or a fork

- **WHEN** a person reads the settled turn in its session or a fork inheriting the entry
- **THEN** the public transcript identifies the channel and conversation alongside the prompt
- **AND** Markdown and JSONL preserve that identification without a delivery secret.

#### Scenario: Interruption and settlement

- **WHEN** an admitted channel prompt appears pending, interrupted or complete
- **THEN** its marker remains bound to the original public entry and ordered additions remain distinguishable
- **AND** reloading the session cannot infer a missing marker from the text.

#### Scenario: Unknown, malformed or downgraded evidence

- **WHEN** a reader does not support the public encoding, its source fails validation or its format tag changes
- **THEN** it refuses the record without silently dropping its origin on a later write.
