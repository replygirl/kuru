# Spec Delta

## ADDED Requirements

### Requirement: Independent development standings, roster effects and experience

Modes MAY declare typed misfit and contradiction findings, per-subject stage standings, ordered membership effects and bounded changes to strengths, thresholds, ranges and participation capacity. Kuru SHALL validate declared peers, roles, distinct observations, values and limits before execution. Each rule SHALL have a closed serializable representation and a safe default.

#### Scenario: Independent subjects

- **WHEN** a synthetic mode declares a theme, a pair and a relationship with different stages
- **THEN** their standings round-trip independently including in progress, stalled and reopened
- **AND** applying the same observations twice to the same prior state gives identical outcomes.

#### Scenario: A step would remove the last required role

- **WHEN** a declared stage would leave a required role uncovered
- **THEN** resolution refuses the development statement and names the role coverage rule.

#### Scenario: An unsafe rule

- **WHEN** a declaration requests unbounded increments, a duplicate parameter, an unauthorized observation, private history transfer or a budget increase
- **THEN** resolution rejects it with a named statement and rule.
