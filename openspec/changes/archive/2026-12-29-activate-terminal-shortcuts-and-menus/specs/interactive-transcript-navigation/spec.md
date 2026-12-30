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
- **THEN** clicks cannot answer it or change the underlying draft or transcript selection.

#### Scenario: Menu ownership

- **WHEN** a picker, path list or command palette owns the interaction
- **THEN** only visible entries and applicable controls respond. Covered conversation targets remain inactive.

## ADDED Requirements

### Requirement: Direct toolbar and menu selection

Visible shortcut labels and menu entries SHALL target the displayed action or choice in the active context. A click MUST keep the existing restrictions on remapping, draft delivery, provider access and review ownership. Clipped, obsolete or hidden targets and released mouse capture MUST NOT trigger a different action.

#### Scenario: Choose a setting

- **WHEN** a reader clicks a toolbar setting and then an item in the filtered picker
- **THEN** the ordinary picker applies the displayed item and the draft stays intact.

#### Scenario: Insert suggestions

- **WHEN** a person clicks a visible command suggestion or file result
- **THEN** the selected suggestion fills the editor without executing a command or reading the selected file.
