## ADDED Requirements

### Requirement: File mentions insert path text only

Typing a mention trigger in the composer SHALL offer a bounded, fuzzy-ranked file and directory picker. Browsing and dismissal MUST preserve the draft and its paste spans. Selection MUST insert just the delimited project-relative path at the trigger, using forward slashes and a trailing slash for directories. Atomic paste events MUST remain literal. The picker SHALL indicate ongoing indexing, empty results, omissions, unreadable entries and incomplete listings.

#### Scenario: Select a path
- **WHEN** the user types the trigger, narrows the list with noncontiguous characters and selects a result
- **THEN** the draft contains the chosen path with clear boundaries, surrounding text remains unchanged, and submitting sends no file contents.

#### Scenario: Cancel while working
- **WHEN** an active turn is running and the user dismisses the picker
- **THEN** the draft and turn are unchanged and the next ordinary cancel remains available.

#### Scenario: Retain literal input
- **WHEN** the user pastes an atomic text event containing the trigger or chooses to type a literal trigger
- **THEN** the composer can send that literal text and the picker cannot silently rewrite it.

#### Scenario: Respect editor capacity
- **WHEN** inserting a path would exceed the shared input limit
- **THEN** insertion is rejected visibly without losing any draft bytes.
