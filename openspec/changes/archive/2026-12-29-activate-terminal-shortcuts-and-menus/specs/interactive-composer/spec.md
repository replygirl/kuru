# Spec Delta

## ADDED Requirements

### Requirement: Direct editor and queue controls

A primary click SHALL operate the displayed composer action and waiting-message controls through the same local editing, submission and queue rules as the equivalent key. Shift-click SHALL extend a draft selection at complete grapheme and paste boundaries. Queue operations MUST identify the visible draft and reject stale selections.

#### Scenario: Select and replace

- **WHEN** a person Shift-clicks in a wrapped editor and types
- **THEN** the visible selection extends from the current caret or existing anchor and only the selected graphemes are replaced.

#### Scenario: Work with waiting messages

- **WHEN** the reader selects a queued row and clicks edit or discard
- **THEN** only that waiting draft is affected. A change in the queue cannot retarget the displayed action to another draft.

#### Scenario: Submit or edit

- **WHEN** a person clicks a displayed send, join, queue or editing action
- **THEN** the ordinary local shortcut handler retains input mode, draft, busy and review restrictions.
