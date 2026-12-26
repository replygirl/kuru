# Spec Delta

## MODIFIED Requirements

### Requirement: Compare named project memory revisions

A provider-free read SHALL compare two reachable project commits or exact retained candidate heads by logical record and owner, optionally selecting one identity. It MUST return deterministic additions, removals and changes within record and byte bounds, with the exact number of matching records omitted. It SHALL leave source data, history and candidate refs untouched.

#### Scenario: Compare layouts and schema versions

- **WHEN** a person compares two main revisions across a layout or supported schema change
- **THEN** the comparison resolves each side with its recorded layout and schema and ignores operation receipts, physical moves, row versions and bookkeeping
- **AND** it groups notes, conversation rows, compaction summaries, membership, relationships and state reports under their own kinds
- **AND** only durable notes and explicitly designated belief records count as beliefs.

#### Scenario: Inspect a retained candidate

- **WHEN** a person compares an exact retained ref, base and head to a named main revision
- **THEN** the result is bounded metadata with no text from the candidate
- **AND** neither the candidate nor main is promoted, changed or opened for writing.

#### Scenario: Selected views must be provable

- **WHEN** either selection is malformed, absent, unreachable, ambiguous or moved
- **THEN** the operation refuses with a typed reason and never reports an empty comparison as success.

#### Scenario: Limited and confidential projections

- **WHEN** an operator limits output or selects one mode and owner
- **THEN** totals and omissions cover only the matching rows
- **AND** a live note excerpt requires a verified durable note address
- **AND** the comparison never discloses conversations, private deliberation, reasoning or raw state and cannot be accessed by a model or tool.

#### Scenario: A learned value changes without a stage

- **WHEN** a person compares committed revisions across a change to a learned parameter or its undo
- **THEN** the comparison shows each changed parameter once, including when the mode has no tracks
- **AND** strength, threshold and range belong to the addressed part, while participation capacity belongs to the mode
- **AND** unchanged tracks and observation counters add no changes, and a revision without learned values remains readable.
