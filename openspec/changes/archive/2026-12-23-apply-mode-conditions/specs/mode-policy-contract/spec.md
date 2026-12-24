## ADDED Requirements

### Requirement: Whole-system conditions and pace
A mode MAY describe a bounded quantity with session or shared scope, declared signal sources, ordered zones, frame choices and independent activation paces. These SHALL remain separate from any actor or authority. An invalid grant or an inconsistent statement SHALL be refused by statement and rule.

#### Scenario: Declaration removes abilities
- **WHEN** a fixture defines zones with different limits and a frame whose identity is hidden from peers
- **THEN** serialization preserves its limits, signal interpretations, restrictions, pace and visibility.

#### Scenario: Condition attempts a grant
- **WHEN** a declaration claims that a condition can confer an ability
- **THEN** validation names the statement and rejects the attempted grant before a turn.
