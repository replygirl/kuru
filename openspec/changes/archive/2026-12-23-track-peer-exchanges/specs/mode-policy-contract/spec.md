## ADDED Requirements

### Requirement: Declared directed questions

A mode MAY choose an exchange on its opening. Its response kinds SHALL identify real answering roles. The declaration SHALL explicitly opt into allowing a repair. An omitted exchange SHALL have no effect on existing behavior, serialization or version identity.

#### Scenario: Checked kinds and roles

- **WHEN** a declaration contains invalid response kinds, no mapping, an unknown role, malformed options or a flow with no deliberation
- **THEN** resolution rejects it before dispatch

#### Scenario: Earlier modes remain compatible

- **WHEN** the opening omits the exchange
- **THEN** no exchange tool or extra request appears and the earlier profile retains its version
