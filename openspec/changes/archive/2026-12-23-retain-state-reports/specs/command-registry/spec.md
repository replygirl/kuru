## ADDED Requirements

### Requirement: Private state timeline inspection

The project memory CLI and the parts and relationships review SHALL provide bounded timeline inspection for one selected identity, including older reports. The CLI SHALL let the person explicitly forget a selected sequence and receive the existing retained-history receipt. Inspection and removal MUST work without a provider.

#### Scenario: Inspect an archived identity

- **WHEN** a person opens the timeline for an archived part or inactive relationship and requests older rows
- **THEN** the viewer preserves that exact identity and distinguishes the recording session, turn or operation and time.

#### Scenario: Remove a report deliberately

- **WHEN** a person uses the report selector on the memory forget command
- **THEN** only that report is selected, the receipt names the identity and sequence, and another memory selection cannot be combined with it.
