# Spec Delta

## ADDED Requirements

### Requirement: Revision-bound attribution for individual writes

A mode-attributed mutation SHALL commit its generation, session when applicable, turn or operation and the responsible writer for each write in the same transaction as the content. A part or relationship writer SHALL identify its instruction by digest. Runtime writes MUST identify no actor. Inspection MUST separate unrecorded history from storage work and recorded modes.

#### Scenario: Mixed and candidate writes

- **WHEN** two actors and the runtime supply separate state writes in one transaction
- **THEN** inspection identifies the writer of each key without storing its text or instruction in the attribution
- **AND** promotion or restore preserves the original version, writers and operation

#### Scenario: Bounded revision reads

- **WHEN** a person requests history or a specific revision
- **THEN** listing carries a bounded version projection and detailed lookup requires a canonical hash reachable from the selected view
- **AND** any requested membership corresponds to that exact revision

#### Scenario: Existing, malformed and oversized data

- **WHEN** a revision predates attribution
- **THEN** the original message and rows remain intact and an unknown writer never acquires a current version
- **AND** oversized, incomplete or inconsistent attribution cannot supply a valid detail record
