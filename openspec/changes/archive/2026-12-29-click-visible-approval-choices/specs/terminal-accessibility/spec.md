# Spec Delta

## ADDED Requirements

### Requirement: Choose a displayed approval with the mouse

With mouse capture enabled, an interactive tool permission or workspace instruction review SHALL accept a primary press and release on the same enabled choice of the same request. Choices MUST come from the completed review layout and dispatch the displayed decision directly without synthesizing a key. The same limits on remembering a grant or approving a complete manifest SHALL apply to keyboard and pointer answers.

#### Scenario: Choose once or deny

- **WHEN** the user presses and releases on one visible option in the current compact or wrapped prompt
- **THEN** the existing decision channel receives that option once. Remapped shortcut labels retain their action, and the draft remains intact.

#### Scenario: Interrupt or replace a review

- **WHEN** the request changes, the terminal resizes or loses focus, the user drags, releases on a different choice, disables capture or supplies another input before release
- **THEN** the partial gesture cannot answer a request, even if a new choice looks identical.

#### Scenario: No available choice

- **WHEN** the user clicks prompt text, disabled persistence, decoration, an incomplete review or a plain terminal
- **THEN** the pointer does not answer the request.
