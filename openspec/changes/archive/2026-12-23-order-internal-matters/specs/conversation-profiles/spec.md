# Spec Delta

## ADDED Requirements

### Requirement: Visible internal work under human control

The terminal SHALL identify a running mode procedure and its current step and offer a stop during or between turns. A personal exercise SHALL take precedence and remain subject to explicit opt-in. Stopping internal work SHALL preserve the draft, conversation and existing exercise controls.

#### Scenario: Stop a mode procedure

- **WHEN** the person stops a procedure during an active provider request
- **THEN** the terminal cancels through the ordinary turn path, waits for settlement and records a stop in the original scope.

#### Scenario: Choose an exercise

- **WHEN** the person opts into a guided exercise while an internal procedure is available
- **THEN** their exercise owns the visible exit and the internal cursor waits until the exercise ends.
