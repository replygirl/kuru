## ADDED Requirements

### Requirement: Paste an image from the local clipboard

Only a deliberate paste-image key in the local attachment panel SHALL ask for a desktop image. Kuru SHALL bind it to the current draft with a visible source and dimensions. The person may review and remove it before sending.

#### Scenario: Select and remove

- **WHEN** the person presses F2 in the image panel with an available image
- **THEN** Kuru adds one checked image, shows any reduction, preserves the text, and sends nothing until the person submits
- **AND** deleting that selection leaves other attachments and text intact

#### Scenario: No usable image

- **WHEN** the clipboard cannot be reached, has no supported image or contains invalid or excessive data
- **THEN** Kuru preserves the draft and previous selections, reports the problem and suggests attachment by path

#### Scenario: Text stays literal

- **WHEN** the person pastes text, edits a path, opens the panel, or presses F2 outside it
- **THEN** that event neither reads clipboard pixels nor submits the draft

#### Scenario: Send after clipboard replacement

- **WHEN** a selected clipboard image changes on the desktop before submission
- **THEN** the reviewed pixels travel with the submitted user message and the normal transcript placeholder appears
