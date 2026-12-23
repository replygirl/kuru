# Spec Delta

## ADDED Requirements

### Requirement: Actor settlement before driver recovery

After a dropped turn or owner loss, the runtime SHALL request cancellation and await actual FIFO worker settlement before recovering a journal, publishing a new session or releasing native exclusion. Elapsed time cannot complete or fail this barrier. Worker loss MUST follow checked failure or recovery handling, without replaying a possibly accepted effect.

#### Scenario: Actor cleanup still pending
- **WHEN** the worker has not settled earlier cancelled work after thirty seconds
- **THEN** the original session remains protected and its replacement waits for settlement.

#### Scenario: Recovery proceeds
- **WHEN** workers acknowledge the barrier
- **THEN** normal hook settlement, memory checks and journal reconciliation continue, preserving any unresolved outcomes.
