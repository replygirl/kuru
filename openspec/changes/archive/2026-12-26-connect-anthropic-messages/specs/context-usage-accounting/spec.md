# Spec Delta

## ADDED Requirements

### Requirement: Account for Messages cache usage

Kuru SHALL combine reported new input, cache reads and cache writes exactly once for the total input of a Messages request. It MUST retain reads and writes as distinct optional components. Missing observations MUST remain distinguishable from measured zeroes in the ledger and user display.

#### Scenario: Receive cumulative counts

- **WHEN** a Messages stream starts with ordinary input, cache reads and cache writes and later updates its cumulative output
- **THEN** input includes all three components exactly once and output uses the final observation
- **AND** the session can distinguish the cached portion from the cost of creating the cache

#### Scenario: Unknown price or incomplete observation

- **WHEN** the selected service reports a cache component without a known price or a historical record lacks the field
- **THEN** the cost view identifies unpriced work and unknown observations
- **AND** existing sessions remain readable without silently attributing usage to another service
