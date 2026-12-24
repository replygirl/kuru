# Durable notes inspection

## ADDED Requirements

### Requirement: Selectively restore one part's earlier notes

Kuru SHALL preview every proposed change to one retained part's project notes against an exact earlier main revision. A confirmed change MUST add a single compensating revision. It MUST allow excluding individual changes, keep a forgotten note absent unless explicitly restored and treat each later removal as a separately confirmed forget. The receipt SHALL identify the original, target and resulting revisions and each row's outcome.

#### Scenario: Preview and confirm

- **WHEN** a person selects a part and an earlier main revision
- **THEN** the preview names every replaced note, every missing historical note and every later note
- **AND** later notes remain current and absent ones stay absent unless the person explicitly chooses the individual sequence
- **AND** an incomplete or oversized selection cannot be confirmed.

#### Scenario: A later forget is durable

- **WHEN** a person confirms selected later forgets
- **THEN** the receipt includes the ordinary forget evidence for each, and prior revisions remain readable
- **AND** a later preview retains the same protection for notes forgotten by a previous revert.

#### Scenario: Atomicity and scope

- **WHEN** the writer commits against the head in a valid preview
- **THEN** the selected notes retain their stable sequences, roles and session binding at the mode's current published location
- **AND** other owners, conversations, compaction records, state reports, development, membership and relationships stay unchanged
- **AND** the mode's consolidation process never runs.

#### Scenario: Refuse stale or ambiguous confirmation

- **WHEN** a main commit intervenes, the proof or selections mismatch, or the owner or layout is ineligible
- **THEN** Kuru refuses without partial effects.
- **WHEN** the reply is lost
- **THEN** a committed outcome requires the exact existing receipt and the operation is never blindly retried.
