# Spec Delta

## MODIFIED Requirements

### Requirement: Bounded selected-session prompt recall

The composer SHALL recall submitted prompts across runs of this project,
offering the selected session first. Ctrl-R SHALL search literal text in both
directions, highlight a match without relying on color, identify its session
and distinguish no match, loading and unavailable history. Limits MUST be
visible. A late result MUST NOT change a cancelled draft or another session.

#### Scenario: Cancel reverse search with an unsent draft

- **WHEN** a user starts Ctrl-R with an unsent draft, browses matches, and cancels
- **THEN** the exact draft, cursor, selection and paste presentation return with no additional prompt dispatch or durable write.

#### Scenario: Recall after changing sessions

- **WHEN** a user dispatches prompts in two sessions and then recalls from each selected session
- **THEN** each list starts with that session's prompts followed by prompts from other active sessions. Origin follows dispatch even if the answer settles later.

#### Scenario: Search while history arrives

- **WHEN** the user types a query before the project read completes
- **THEN** the current query determines the highlighted preview or a plain no-match state. Only explicit acceptance replaces the saved draft.

## ADDED Requirements

### Requirement: Word movement and visible draft selection

The composer SHALL support word motion and deletion, Shift selection,
replacement, deletion, cut and copy across wrapped and multiline text.
All positions MUST respect complete graphemes. Selection MUST remain visible
with color and motion disabled. Ctrl+C SHALL keep its cancel and quit roles.
Only a deliberate clipboard action may send the selected literal.

#### Scenario: Select and replace across lines

- **WHEN** a person extends a selection across wrapping, a joined emoji, combining marks and line endings and types
- **THEN** only the highlighted source range changes. No partial grapheme remains.

#### Scenario: Select a compact paste

- **WHEN** a selected range intersects a compact paste
- **THEN** a destructive edit or clipboard action reveals the literal before acting. A failed cut preserves the draft.

### Requirement: Grouped reversible edits

Bounded composer undo and redo SHALL restore exact bytes, paste metadata,
selection and cursor across typing, erasure, replacement, paste, chip
removal, completion and accepted recall. Adjacent edits of one kind SHALL
group deterministically independent of typing speed. New edits invalidate
redo. Submission and session switches MUST clear prior edit history.

#### Scenario: Correct an entire edit

- **WHEN** a person accepts a completion, replaces text and undoes both edits
- **THEN** each undo reverses one logical edit. Redo restores those edits without changing the queue.

#### Scenario: Cancel or switch

- **WHEN** the person cancels work or changes sessions while a draft exists
- **THEN** the unsent draft survives. Earlier submitted or other-session text cannot return through undo.
