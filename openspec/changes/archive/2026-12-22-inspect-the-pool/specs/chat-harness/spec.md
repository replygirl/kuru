## ADDED Requirements

### Requirement: Rendered peer pool inspection

The terminal SHALL show an interactive overlay of active and archived parts with role, identity, current activity and last modeled state. A relationship view MUST show kind, members, availability, its recorded activity, its own paged history and notes. Inspection MUST preserve drafts and the conversation, keep private bodies and raw records out of the display and release focus on Escape. Ctrl+P SHALL open inspection from an idle draft.

#### Scenario: Move between the pool and a relationship

- **WHEN** someone opens the panel from an idle draft, selects a relationship, reads activity then pages history and notes
- **THEN** the selected identity and omissions stay visible, the narrow screen uses the available area and Escape returns to the same draft.

#### Scenario: Read an archived peer or an incomplete history

- **WHEN** the selected part is archived, lacks a report or the selected relationship has no recorded formation
- **THEN** the terminal clearly identifies the missing or inactive state without estimating history.

#### Scenario: A page cannot be read

- **WHEN** an identity is unavailable or an older page is refused
- **THEN** the overlay shows an explicit read failure, exposes no raw error and does not imply that the retained history ended.
