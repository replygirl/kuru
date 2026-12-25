# Spec Delta

## ADDED Requirements

### Requirement: Declared arrangements among equals

Modes SHALL independently express an order of opportunities, groups, directed pairs, distances, strengths that change with events, coupling and outside parties. These declarations SHALL round-trip as data with named empty defaults. Invalid references, overlapping ranks, cycles, out-of-range strengths and requests for standing command SHALL identify the statement and rule. No arrangement SHALL transfer authority.

#### Scenario: A circular order or a commanding rank

- **WHEN** a mode repeats a unit in two tiers or asks a unit to direct another
- **THEN** resolution refuses that statement and a request for standing command identifies the equal-peer rule.

#### Scenario: Declarations survive storage

- **WHEN** a fixture declaration is serialized and read back
- **THEN** it resolves to the same checked arrangement, while modes omitting those choices keep their former behavior.
