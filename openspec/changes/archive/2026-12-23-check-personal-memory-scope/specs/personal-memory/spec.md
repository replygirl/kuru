## ADDED Requirements

### Requirement: Distinct checked memory scopes

A storage address SHALL identify exactly one canonical project or personal scope by a lowercase SHA256 digest. Personal addresses SHALL only identify a named store or an actor's durable notes under the requested mode, owner and layout. Session, private history, transcript and pool state authority SHALL remain project-only.

#### Scenario: Address binds the complete scope

- **WHEN** two scopes carry the same digest under different prefixes
- **THEN** the actor's note and named-store addresses are distinct and validation against the other scope fails

#### Scenario: A personal scope cannot satisfy an ordinary session grant

- **WHEN** the caller supplies a personal scope in a project memory request
- **THEN** grant construction refuses before a session or private history is selected

### Requirement: One checked person per private data directory

Kuru SHALL create a data directory's personal identity only on an explicit request with proof that no personal memory exists. The versioned marker SHALL be checked against the private directory and existing personal inventory. Missing, ambiguous, damaged and mismatched evidence SHALL have distinct failures. Inspection SHALL never generate a replacement or consult project or provider state.

#### Scenario: Two initializers race

- **WHEN** two concurrent callers initialize one unused directory
- **THEN** they resolve the same durable identity and another directory resolves a different identity

#### Scenario: The marker no longer matches retained records

- **WHEN** a marker is removed, duplicated, unreadable or copied from another directory beside retained memory
- **THEN** inspection and initialization fail with the relevant typed refusal before creating or opening a database

#### Scenario: The data directory changes while retained

- **WHEN** a path or marker is replaced after discovery
- **THEN** revalidation refuses a stale binding without modifying either location
