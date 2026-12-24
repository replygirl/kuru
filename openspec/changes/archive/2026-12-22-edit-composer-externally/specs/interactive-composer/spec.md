# Spec Delta

## ADDED Requirements

### Requirement: Private external draft editing

The interactive CLI SHALL allow Ctrl+O to edit the full literal idle draft through a private file outside file-tool access. It SHALL choose a nonempty VISUAL, then EDITOR, including arguments, then a named native default. Only the invocation environment may choose that command. A validated changed save SHALL replace the draft as one undoable edit without submitting. The CLI MUST remove staging on return, retain the draft on failure and visibly explain the outcome.

#### Scenario: Edit a compact paste

- **WHEN** VISUAL with arguments and EDITOR are both set, and Ctrl+O is pressed with a collapsed paste and an active selection
- **THEN** VISUAL receives the complete original bytes. The edited multiline draft remains unsubmitted and undo restores the original paste and selection.

#### Scenario: Select the editor or default

- **WHEN** VISUAL is absent
- **THEN** a configured EDITOR wins. With neither variable configured, Kuru identifies and launches Notepad on Windows or nano or vi on Unix.

#### Scenario: Protect a failed draft

- **WHEN** the program is missing, exits unsuccessfully, is interrupted or leaves invalid text, an unsafe file or a save exceeding the draft or queued-byte limit
- **THEN** no replacement or partial import occurs. The input, cursor, paste metadata and previous edits remain usable. Temporary files are cleaned up and a cleanup failure is itself reported.

#### Scenario: Keep the editor idle

- **WHEN** work is active or a modal control owns input
- **THEN** pressing the key cannot launch an editor, accept a choice or submit the draft.
