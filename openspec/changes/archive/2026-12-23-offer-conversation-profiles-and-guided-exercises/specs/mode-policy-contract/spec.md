# Spec Delta

## ADDED Requirements

### Requirement: Bounded guided exercise declarations

A mode SHALL be able to declare exercises using ordered steps, bounded repeats, optional entries and a checked return to an earlier step. The statement SHALL round-trip as data and expose an empty default. The contract SHALL name the broken rule for malformed scope, bounds or transitions. Built-in modes SHALL contain no exercise content without explicit approval.

#### Scenario: Conditional progress

- **WHEN** a step's entry condition is unmet
- **THEN** the runtime skips that optional step or returns to its earlier declared destination within the same total bound.

#### Scenario: Invalid return

- **WHEN** a declaration requests a forward return or a cycle without intervening work
- **THEN** resolution refuses the exercise statement before any actor request.
