## ADDED Requirements

### Requirement: Revision identity across sealing

Sealing a project MUST preserve checked logical revision references and pending receipt resolution across the change in native hashes. Each translated revision MUST still meet the selected branch and reachability checks. A restored copy MUST retain historical reads and receive fresh store authority.

#### Scenario: An acknowledged write loses its reply
- **WHEN** the same checked project probes that operation after sealing
- **THEN** the original request proves its result, a different request is rejected and no mutation runs again

#### Scenario: Checked historical read
- **WHEN** a caller selects a prior revision after sealing or restoring a protected backup
- **THEN** the exact logical cut resolves with its original content and the owner's normal selection rules

#### Scenario: Damaged mapping
- **WHEN** a protected store cannot prove its complete recorded mapping
- **THEN** admission fails before a translated revision can authorize a read or write
