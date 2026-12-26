## ADDED Requirements

### Requirement: Marker-only protection status
The doctor SHALL distinguish unsealed from sealed project memory in its human and JSON output using only checked local metadata. It MUST identify unfinished conversion and avoid claiming content verification from a marker alone. This check SHALL NOT resolve or present a key, start a store or write state.

#### Scenario: Readable metadata
- **WHEN** doctor inspects a protected project without keychain access
- **THEN** the marker remains reportable separately from deeper storage health

#### Scenario: Unfinished conversion
- **WHEN** a stopped conversion still retains the original or awaits predecessor cleanup
- **THEN** the report identifies the incomplete step and does not describe the entire directory as sealed
