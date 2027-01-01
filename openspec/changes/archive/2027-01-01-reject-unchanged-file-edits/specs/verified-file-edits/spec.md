## MODIFIED Requirements

### Requirement: Exact-context file edits

Kuru SHALL offer a native `file_edit` tool for bounded regular files below the checked project root. Its ordered hunks MUST match the captured source bytes and context uniquely without overlap. A stale, ambiguous, malformed, oversized or byte-identical edit MUST fail before any target mutation. Kuru MUST recheck the expected source bytes and checked target identity immediately before publication and MUST NOT guess a different hunk location or partially publish a multi-hunk edit.

#### Scenario: Ambiguous second hunk
- **WHEN** a two-hunk edit has one valid hunk and one ambiguous or stale context
- **THEN** the original file remains byte-identical and no checkpoint is marked applied.

#### Scenario: User changes the target before publication
- **WHEN** the captured source or checked target identity changes before an edit is published
- **THEN** the edit reports a conflict and does not overwrite the user's file.

#### Scenario: A proposed edit makes no change
- **WHEN** a new file_edit plan reproduces the original bytes, including when several hunks cancel each other out
- **THEN** Kuru reports that the file would be unchanged before creating a checkpoint or replacing the file, preserving its identity and existing undo history.
