## ADDED Requirements

### Requirement: Declared personal durable locations

A mode MAY place the durable notes of named seeded parts or canonical relationships and selected declared stores in personal memory. The runtime MUST validate the declared identities and store grants. A live actor that only reuses an identifier MUST NOT gain a different principal's authority. Project storage remains the default. All conversation histories, state, topology and compaction records SHALL remain project scoped.

#### Scenario: A mode opts in selected records

- **WHEN** a mode places one part's notes and a declared store in personal memory
- **THEN** only the selected part can receive its notes and the store still checks its named readers and writers
- **AND** ordinary private reads cannot follow the personal grant into a fallback project namespace.

#### Scenario: An identity or relationship is not declared

- **WHEN** a declaration names an unrecognized part, store or noncanonical relationship
- **THEN** mode validation refuses the statement before actor work.

#### Scenario: A project supplies a different principal

- **WHEN** a live roster uses a personal owner's identifier for a different part or a relationship with different members
- **THEN** that principal has no access to the selected personal location.
