## ADDED Requirements

### Requirement: Review and inspect a configured actor destination

Kuru MUST request a local sharing decision before contacting a previously unconfirmed assigned destination with project work. The decision SHALL bind the current project store to the exact recipient and be reusable for the same recipient across sessions. The terminal SHALL show effective provider and source and distinguish file assignments from changes to remembered Codex choices.

#### Scenario: Withhold or confirm
- **WHEN** an actor first needs a new destination
- **THEN** no, cancellation or an unavailable reviewer leaves that destination untouched and sends no request elsewhere on that actor's behalf
- **AND** an affirmative local answer permits that destination and avoids a second review after restart or resume

#### Scenario: Inspect selections and usage
- **WHEN** the person inspects part choices or the cost report
- **THEN** the current assignment and its source can be distinguished from the provider that handled earlier requests
- **AND** a Codex model change cannot silently modify another provider's settings
