## ADDED Requirements

### Requirement: Explicit digest removal and remaining influence

The person SHALL be able to inspect a bounded page of digest evidence and forget one selected digest by its ordinary note address. Its receipt MUST name every remaining digest derived from it and warn that those records may still reflect it. The originals become eligible for context subject to other active coverage, current access and normal limits.

#### Scenario: Another digest still covers a source

- **WHEN** a person forgets an earlier digest and a later one covers it
- **THEN** the receipt identifies the later digest and warns about influence
- **AND** a substituting mode still uses the remaining coverage

#### Scenario: The last covering digest is removed

- **WHEN** the person forgets the last covering digest after a later conversation
- **THEN** eligible originals can return without changing the newer conversation
- **AND** a checked selective restore can recover the digest and its evidence
