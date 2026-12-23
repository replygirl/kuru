# Spec Delta

## ADDED Requirements

### Requirement: Progress-aware outbound protocol I/O

MCP and outbound A2A requests SHALL end on completion, failure, cancellation or lost progress. Kuru MUST detect stalled setup, response reads and MCP pipe writes without imposing a total request time. Existing request identities, byte limits, alias isolation, cancellation and uncertainty rules MUST survive every wait.

#### Scenario: Response exceeds the silence interval in total

- **WHEN** HTTP body chunks or parts of a stdio frame arrive with each gap inside the inactivity allowance
- **THEN** Kuru accepts the bounded response even after the previous total limit

#### Scenario: An operation stalls

- **WHEN** dispatch or response data stops progressing
- **THEN** Kuru ends the stalled operation without treating an unconfirmed effect as absent or replaying its dispatch

#### Scenario: A server reports progress without completing

- **WHEN** an MCP peer keeps sending side messages without a matching result
- **THEN** the exchange remains bounded by the protocol's existing response bytes or side-message count and can still be cancelled
