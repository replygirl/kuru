## ADDED Requirements

### Requirement: Select images on a local draft

A terminal user SHALL be able to attach, inspect and remove project images before explicitly sending the current prompt. The composer SHALL preserve the draft on a failed selection and show a placeholder for selected and submitted images. Attachments SHALL stay with their exact local submission and session. A relay, non-prompt command or later draft SHALL NOT inherit them.

#### Scenario: Failed and removed selections

- **WHEN** a person adds a valid picture, tries an invalid one and removes the original
- **THEN** Kuru shows each outcome and leaves the original draft editable without an image

#### Scenario: A selected file changes before send

- **WHEN** the terminal submits a prompt after the source file was replaced
- **THEN** the reviewed prepared bytes reach the selected recipients in order, and neither the path nor image data appear in queue notifications

#### Scenario: Input and authority remain distinct

- **WHEN** pasted text contains line breaks, a relay submits a matching string or the draft's session changes
- **THEN** no automatic attachment or submission occurs and no other caller acquires those pixels
