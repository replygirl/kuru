## ADDED Requirements

### Requirement: Newer data has an actionable refusal

An observed project or usage schema above the executable's supported maximum SHALL produce a distinct newer-memory refusal before data access, migration or activation. User diagnostics MUST identify the affected schema, both versions, unchanged data and the need for a newer Kuru. Direct opens, the checked private service and backup verification or restore MUST preserve this condition.

#### Scenario: Older executable opens newer data
- **WHEN** the executable finds a newer committed project schema or usage ledger
- **THEN** it exits unsuccessfully with the named diagnostic and leaves branches, revisions and working sets unchanged.

#### Scenario: Newer peer or backup
- **WHEN** a checked service advertises a newer schema or an incoming backup contains one
- **THEN** the client reports the same refusal without admitting a session or publishing the backup.
