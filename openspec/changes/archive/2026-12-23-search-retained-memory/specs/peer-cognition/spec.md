## ADDED Requirements

### Requirement: Private search by a part

A part offered note recording during a turn SHALL be able to request a search under its current grant. Results MUST be bounded data for the requesting part. The runtime SHALL keep query arguments, companion content and returned words out of saved call projections, public events, other actors and reusable receipts. The existing trusted tool hooks remain applicable.

#### Scenario: Different sessions and owners

- **WHEN** a part searches for a past decision
- **THEN** it may find its own eligible notes, summaries and consolidated records with origin information
- **AND** it never receives another part's private rows or another session's raw private text
- **AND** its public transcript uses the same input rewrites as its ordinary provider view

#### Scenario: Explicit recall and current standing

- **WHEN** a part searches a private note stream
- **THEN** the owner checks current visibility before reading wording
- **AND** an explicit search can find aware and unattended items but reveals no words, counts or omissions for implicit, barred, too weak, held or unavailable items

#### Scenario: The permission changed

- **WHEN** the part's grant changes between pages or before opening a source
- **THEN** no withdrawn material can reach the part through an older reference
- **AND** personal material requires a live personal grant, the selected store and approved destination

#### Scenario: A private search uses configured hooks

- **WHEN** a hook rewrites the search or repeats the arguments in an annotation
- **THEN** the effective search still requires checked access
- **AND** recorded results omit the private query and returned words while retaining the tool outcome
