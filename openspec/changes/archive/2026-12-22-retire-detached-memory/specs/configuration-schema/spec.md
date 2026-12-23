# Spec Delta

## MODIFIED Requirements

### Requirement: Bounded memory-service retention configuration

The native parser and published configuration schema SHALL accept the legacy integer `memory.service_idle_timeout_secs` from 0 through 300 and SHALL default it to 30. The key MUST have no effect on owner lifetime, tools, providers or workspace authority. Invalid values MUST be rejected before configured memory startup.

#### Scenario: Idle preference boundaries
- **WHEN** an invocation selects zero, 30 or 300 through an existing configuration layer
- **THEN** both parser and schema accept the same bounded value, and all choices yield the same shutdown behavior. Negative, noninteger and greater-than-300 values are rejected.
