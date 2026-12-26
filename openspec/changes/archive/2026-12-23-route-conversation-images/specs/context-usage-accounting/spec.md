## ADDED Requirements

### Requirement: Bound visual input through admission and history

Kuru SHALL check cumulative prepared image bytes, count and normalized dimensions before the first user message append. Required visual input SHALL survive request fitting intact or fail before dispatch. Previously retained images SHALL contribute to actual visual input sizing when selected, with whole-message history omissions accounted for and original records preserved.

#### Scenario: An oversized group

- **WHEN** individually valid images exceed an aggregate message bound
- **THEN** the local submission fails before any partial append or provider dispatch

#### Scenario: History exceeds an image limit

- **WHEN** required input fits but the candidate history exceeds a visual limit
- **THEN** Kuru can use a fitting prefix for compaction or omit optional history with omission accounting, without mutating the source records
