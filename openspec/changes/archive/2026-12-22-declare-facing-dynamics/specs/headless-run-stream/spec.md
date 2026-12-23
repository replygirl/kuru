## ADDED Requirements

### Requirement: Bounded public speaker selection

A JSONL v1 selecting status and a successful terminal record SHALL carry bounded public identifiers for the speaker, dynamic, rule and any fallback when recorded. The terminal record MUST reflect the last dispatched choice independently of earlier status delivery. Private reasons, scores, notes, messages, contributions and tool data MUST remain absent from this projection. Missing legacy evidence MUST NOT be invented.

#### Scenario: Status coalescing

- **WHEN** a selection status is replaced before a completed record is delivered
- **THEN** the terminal record still identifies the final dispatched choice using public fields only.

#### Scenario: An older recorded choice

- **WHEN** a completed turn predates dynamic identifiers
- **THEN** the existing event replays and no new dynamic or rule is ascribed to it.
