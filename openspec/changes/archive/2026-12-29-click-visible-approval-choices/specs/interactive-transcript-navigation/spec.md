# Spec Delta

## MODIFIED Requirements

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

- **WHEN** a permission or instruction overlay owns the screen
- **THEN** only a complete primary click on an enabled choice of that review can answer it. Pointer input cannot operate the covered controls or change the underlying draft or transcript selection.

#### Scenario: Menu ownership

- **WHEN** a picker, path list or command palette owns the interaction
- **THEN** only visible entries and applicable controls respond. Covered conversation targets remain inactive.
