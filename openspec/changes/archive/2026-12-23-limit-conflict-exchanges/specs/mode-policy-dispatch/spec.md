## ADDED Requirements

### Requirement: Admit an evidence request only once

For a conflict with a single exchange, the runtime SHALL admit at most one peer-work request or speaking consultation between its members during a turn while the matter is open. The first admission counts for the whole relationship in either direction. It MUST NOT carry into another turn.

#### Scenario: Further requests after the first admission

- **WHEN** either member tries again during a handoff, a continuation, a change of speaker or the revision of an open proposal
- **THEN** the attempt is refused before another job, recipient request or delivery notice
- **AND** no private request body or hidden relationship detail appears in the refusal

#### Scenario: A request cannot be admitted

- **WHEN** a route, permission, input, capacity check or other open matter prevents admission
- **THEN** none of the affected allowances is consumed
- **AND** neither a held message nor an ordinary one-way contribution requests a consultation

#### Scenario: An unrelated contribution

- **WHEN** a member checks the workspace, asks an unrelated peer, votes or acts on a later turn
- **THEN** the spent allowance does not interfere
- **AND** all ordinary authority, participation and budget checks continue to apply
