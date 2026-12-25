## ADDED Requirements

### Requirement: Versioned digest coverage

A digest SHALL be an added record in the candidate's own notes. It MUST name the mode, owner, session, recording time, writing dream, direct sources and bounded transitive coverage. Neither staging nor promotion may change the original records. Substitution applies only to unchanged, covered sources in ordinary context with a current grant and an explicit policy.

#### Scenario: A digest covers an earlier digest

- **WHEN** the person inspects the newer digest before and after promotion
- **THEN** its links include the older digest and the earlier sources
- **AND** only the candidate sees the new record before promotion

#### Scenario: The person corrects a covered note

- **WHEN** the original wording changes, also on live memory while a dream still holds the digest on its candidate
- **THEN** the earlier coverage cannot hide the correction
- **AND** the earlier digest keeps its original links

#### Scenario: Parent and restored stores

- **WHEN** a permitted child reads a published digest or the person opens a restored backup
- **THEN** coverage follows the same checked logical owner and original sequences
- **AND** the child cannot write the parent

#### Scenario: Retention across dream undo

- **WHEN** a person reverses a membership change made in the same dream
- **THEN** the digest and its sources remain in memory
