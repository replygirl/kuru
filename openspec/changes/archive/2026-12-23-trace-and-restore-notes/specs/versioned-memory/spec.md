# Versioned memory

## ADDED Requirements

### Requirement: Trace a selected record to the write that produced it

A provider-free operator read SHALL resolve a durable note or context summary at a checked main revision or exact retained candidate and identify the revision that introduced the record. It MUST distinguish a recorded turn, a known standalone operation and an unknown origin. It MUST use stored row and commit evidence without inferring a writer from timing or nearby commits. Context summaries MUST retain their own kind.

#### Scenario: Interleaved sessions and later changes

- **WHEN** a different session writes and a note's wording subsequently changes
- **THEN** looking up the original revision returns its recorded introduction
- **AND** looking up the later revision also identifies the later wording's write
- **AND** a layout move alone leaves that attribution intact.

#### Scenario: Independent operations and earlier data

- **WHEN** the producer was a manual compaction
- **THEN** the summary records its producing operation and invocation without claiming a turn or presenting it as a belief.
- **WHEN** an older note predates producer evidence
- **THEN** its introducing revision remains identifiable with an explicit unknown producer.

#### Scenario: Confidential reads

- **WHEN** the address belongs to another identity, was absent at the selected cut, names a conversation row or uses an unresolved candidate
- **THEN** the read refuses without revealing any content.
- **WHEN** the lookup succeeds
- **THEN** it discloses origin metadata alone and leaves memory and the selected ref unchanged.
