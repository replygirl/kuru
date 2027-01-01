## ADDED Requirements

### Requirement: Offer the optional reviewer in interactive chat

Kuru SHALL offer the local reviewer in interactive chat once per model revision for a given private data directory and leave the same controls available later. Displaying the offer MUST NOT interrupt composition, start a transfer or grant a permission.

#### Scenario: A user starts a conversation without a model
- **WHEN** the user starts interactive chat with a new private data directory
- **THEN** a compact invitation describes the optional download and how to open it while chat remains usable

#### Scenario: The available reviewer changes
- **WHEN** a previous revision was offered and the active revision changes
- **THEN** Kuru offers the new revision once and requires fresh consent to download it

### Requirement: Manage and route local review explicitly

The terminal SHALL expose a confirmed download, progress, cancellation, repair and confirmed removal of the shared local model in rich and plain chat. Selecting Local MUST keep unresolved permission decisions off every remote review route even when the saved model is unavailable.

#### Scenario: The user accepts the offer
- **WHEN** the user confirms after seeing the source, size, scope and limitations
- **THEN** Kuru selects local review for that checkout and runs the verified installation without blocking chat

#### Scenario: A local review cannot run
- **WHEN** the weights are missing, removed, incomplete or invalid, or the action falls outside local coverage
- **THEN** unresolved actions require a human and no cloud reviewer receives the evidence

#### Scenario: A download ends early
- **WHEN** the user cancels or closes the terminal before publication
- **THEN** the owned transfer stops without replacing a working model with partial bytes

#### Scenario: Removing the model
- **WHEN** the user confirms removal for the shared private data directory
- **THEN** the current model is removed and checkouts that selected Local retain their choice
