## ADDED Requirements

### Requirement: Separate checked owner for personal records

The memory service SHALL admit a personal store only after checking the exact private data directory, selected personal scope and retained identity path. Personal and project stores SHALL have independent ownership, physical storage and revision histories. An ordinary project open MUST still verify its canonical project. Personal storage MUST NOT import legacy project rows or be admitted for session ownership.

#### Scenario: Independently authorized projects share a person

- **WHEN** two clients in different workspaces write to the same checked identity
- **THEN** both use one personal store and both acknowledgments survive a fresh attachment after its owner exits

#### Scenario: Identity admission fails before election

- **WHEN** a caller supplies an unrelated marker, data directory, scope or personal path
- **THEN** no client attaches, no owner is elected and no new database is provisioned for the mismatched location

#### Scenario: The service disappears before a reply

- **WHEN** a personal write loses its reply
- **THEN** the existing store's checked owner and exact operation outcome govern recovery without replay or substitution of a fresh store

### Requirement: Bounded personal storage access

A personal view SHALL resolve only its own named stores and owner-specific durable notes, separated by mode and checked identity. The service SHALL reject project driver, history, state and transcript operations against a personal store. Each personal write SHALL use the selected store's own revision and receipt. Reads SHALL be bounded.

#### Scenario: Project requests cannot acquire personal authority

- **WHEN** an attached personal client submits a foreign address, session request or project state operation
- **THEN** the owner rejects it without publishing a revision

#### Scenario: Two personal data directories

- **WHEN** the same mode and owner writes a note and a shared record in one data directory
- **THEN** a client using the second identity cannot read those rows from its own store
