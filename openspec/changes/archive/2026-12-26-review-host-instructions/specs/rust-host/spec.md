## ADDED Requirements

### Requirement: Review supplemental instructions privately

The Rust host SHALL be able to opt into private, one-use review of a complete supplemental instruction manifest. Opening a workspace or enabling tool review MUST NOT grant this authority. Responses MUST reach only the live evaluator for the offered request. They MUST NOT create a durable grant or bypass replanning.

#### Scenario: Nested instructions or a project skill

- **WHEN** a host opted into instruction review and an actor requests a new nested instruction source or project skill that needs review
- **THEN** the host receives its full safe manifest, request ID and turn ID in a private offer
- **AND** it can consent once or reject the offer
- **AND** a newly instructed mutation returns for replanning before any write

#### Scenario: Missing or stale approval

- **WHEN** a complete offer cannot be made, the host declined review or a reply belongs to a different or closed question
- **THEN** the reply grants no new authority and no private review data enters public events

### Requirement: Report startup scope changes

The Rust host SHALL report unverified worktree identity before opening independent memory and explain unavailable external agents after resolving configuration. The embedding guide MUST explain initial account setup and destination confirmation for its data directory.

#### Scenario: Unexpected scope or availability

- **WHEN** the workspace cannot be verified as a linked checkout or an external agent cannot be activated
- **THEN** SDK launch reports the same safe diagnostic for that condition as local CLI startup
