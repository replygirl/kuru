## ADDED Requirements

### Requirement: Separate profile capabilities

A mode SHALL declare profile readers and direct writers independently. It MAY grant eligible readers permission to suggest sourced changes or restrict reading to confirmed entries. Access requires checked project consent and a verified recipient. The default MUST grant no profile access. Personal notes, shared stores, speaker selection and profile access MUST remain independent.

#### Scenario: Reader and author differ

- **WHEN** one part has direct writing, another has only reading and a third has neither
- **THEN** the writer may append without prior review, the reader may inspect eligible entries, and the third has no access
- **AND** a part cannot replace a different author's entry

#### Scenario: Active readers

- **WHEN** a mode explicitly names the active roster as readers
- **THEN** the grant includes newly admitted enduring parts and excludes inactive, guest and unrelated identities
- **AND** a changed seeded identity cannot inherit another principal's personal authority

#### Scenario: A project or turn disallows sharing

- **WHEN** personal memory is off, unapproved, revoked, withheld by a rule or unavailable for third-party ingress
- **THEN** no profile access is admitted, irrespective of the declared roster
