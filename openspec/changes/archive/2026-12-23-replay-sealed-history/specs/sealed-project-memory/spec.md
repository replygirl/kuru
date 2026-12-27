## ADDED Requirements

### Requirement: Private reconstruction of sealed history

Existing history SHALL be rebuilt in a separate private stage. Every protected payload MUST be sealed before it reaches the replacement engine, including historical, private and candidate values. A completed stage MUST match the source's retained logical revisions and branches. Incomplete, ambiguous or unsupported histories MUST be refused with the original retained.

#### Scenario: A conversation was later forgotten
- **WHEN** a user asks to seal a project whose old revision still holds that conversation
- **THEN** the protected history preserves both the older record and the later removal without copying readable chunks to the replacement

#### Scenario: Candidate and usage refs
- **WHEN** conversion reads independent candidate and usage branches
- **THEN** their base relationships and separate records survive, including proved merges, and no candidate is promoted by conversion

#### Scenario: Unverified source or incomplete replay
- **WHEN** a source has an unsupported table or working set, or a replacement revision fails verification
- **THEN** the operation refuses the replacement and the original remains available for diagnosis or retry
