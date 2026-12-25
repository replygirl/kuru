# Spec Delta

## ADDED Requirements

### Requirement: Checked internal priorities and procedures

A mode SHALL be able to order named matters by a fixed list or measured need and declare a shared procedure over those matters. Its steps SHALL use the exercise bounds, repeats, conditions and returns. Only an exact matter reference SHALL be admitted as a step instruction. No statement SHALL start a personal exercise or grant standing authority.

#### Scenario: Resolve an internal plan

- **WHEN** an author declares eligible voices, their matters and a bounded return
- **THEN** the declaration round-trips with the same order, conditions and shared scope.

#### Scenario: Attempt to supply an exercise instruction

- **WHEN** the mode supplies free text for a step or names an unavailable matter
- **THEN** the runtime refuses the statement and names the violated rule before any actor request.
