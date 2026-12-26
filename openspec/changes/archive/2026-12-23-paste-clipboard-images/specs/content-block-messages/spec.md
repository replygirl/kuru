## ADDED Requirements

### Requirement: Prepare clipboard images with the attachment codec

Kuru SHALL apply existing image safety, scaling, draft, context and provider limits to clipboard input. Native bitmap interchange SHALL be confined to its platform source.

#### Scenario: Encoded transfer

- **WHEN** a selected clipboard supplies encoded file bytes
- **THEN** the file size, signature, still-image and decoding checks apply before admission

#### Scenario: Native bitmap

- **WHEN** the selected clipboard supplies a native bitmap
- **THEN** Kuru bounds the native representation, dimensions and decoded allocation, then uses the same orientation, proportional scaling and normalized PNG output as file input
- **AND** a file of a clipboard-only type still fails file selection

#### Scenario: Invalid and repeated input

- **WHEN** an image fails validation or adding it would exceed the draft budget
- **THEN** the selection fails without adding any bytes, and diagnostics contain no clipboard body
