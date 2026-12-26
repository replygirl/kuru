# Spec Delta

## ADDED Requirements

### Requirement: Protected value capacity

The next checked storage schema SHALL allow protected values to retain every accepted logical length. SQL filters and page limits MUST account for authenticated framing without widening the logical budgets. Upgrade MUST preserve ordinary unsealed values and keep older supported snapshots readable.

#### Scenario: Full label
- **WHEN** a session with the maximum accepted UTF-8 label is saved under sealing
- **THEN** it reopens unchanged while a label over the established maximum remains inadmissible
