# Spec Delta

## ADDED Requirements

### Requirement: Mode-owned private locations

A validated memory declaration SHALL resolve one distinct history and notes pair per retained identity, including relationships. Grants, actor reads and writes, compaction, inspection and selected deletion MUST use the checked location. Layouts SHALL preserve project and mode scope, public transcript and bookkeeping keys, authorization and exact reference behavior.

#### Scenario: Scoped declarations

- **WHEN** a mode declares separate history and note groups
- **THEN** a round-trip through the declaration preserves both locations, consolidation and store grants, including after reopening.
- **AND** scopes that escape their owner, alias locations or collide are refused before a request or candidate write.

#### Scenario: Continuity under alternate layouts

- **WHEN** a candidate runs under an alternate layout or the user switches modes and back
- **THEN** accepted notes, private history and compact summaries stay with their owners, later turns remain through undo, and the transcript keeps its original location.

### Requirement: Atomic carry-over of a mode layout

Before an affected mode can work under changed locations, the checked writer SHALL validate all retained owners and destinations and move each private namespace, summary and cursor with its layout descriptor in one versioned transaction. No competing session or earlier candidate may publish under the old layout during that change.

#### Scenario: Move on the authorized view

- **WHEN** a layout changes with material from multiple sessions and unattributed history
- **THEN** the current records keep exact owners, signed sequences, roles and session attribution and earlier revisions remain available.
- **AND** requests still omit foreign raw history, unattributed rows and withheld sources, while the person can inspect retained data.

#### Scenario: Refuse an incomplete or interrupted move

- **WHEN** a stored identity or store has no destination
- **THEN** the change refuses before writing and identifies the owner.
- **AND** an interruption before publication leaves the earlier layout and rows in force.

### Requirement: Conditional revision of a part's note

A mode MAY allow a named part to revise a visible current private note after its declared turn threshold. Kuru MUST require the exact current row and original wording and publish one compensating revision retaining historical text. The reference profile SHALL allow no revision and request no notification of a human correction.

#### Scenario: Revise only current authorized wording

- **WHEN** an authorized actor uses a reference from its own current note
- **THEN** its next request sees the revised wording and the earlier revision retains the prior wording.
- **AND** stale references, another owner, a shared entry, private history, a summary, a withheld source and an unauthorized phase or policy cannot be revised.
