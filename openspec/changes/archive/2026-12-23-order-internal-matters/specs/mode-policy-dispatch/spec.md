# Spec Delta

## ADDED Requirements

### Requirement: Priority inside the existing speaking decision

The runtime SHALL apply the current internal step, then ordinary matter order, among the admitted speaking candidates. The selected request SHALL name its matter. Human events SHALL retain the rule, prioritized matter and ordinary leading matter when named. Existing targeting, grants, activation, authority, budgets and ability limits SHALL still apply.

#### Scenario: Lower activation receives priority

- **WHEN** a fixed or need-based rule places a named matter ahead of the most active matter
- **THEN** the chosen peer handles its matter with one ordinary speaking opportunity and a recorded reason.

#### Scenario: Priority cannot obtain another opportunity

- **WHEN** a target, active focus or admission limit excludes the preferred peer
- **THEN** the runtime honors the existing restriction without another model request.

### Requirement: Shared progress on actual completion

A procedure SHALL advance only with the durable completion of work on its current step. It SHALL resume across sessions of the same mode and project, honoring the checked condition and return rules. Exact retries, concurrent completions of one step and refused checkpoints SHALL NOT cause an extra advance. Stop SHALL prevent later use of a stale cursor.

#### Scenario: Continue and return

- **WHEN** a second session completes a step whose successor requires additional work
- **THEN** it observes the earlier session's progress and returns to the declared earlier step.

#### Scenario: Concurrent completion and stop

- **WHEN** sessions complete the same step or a stop races with completion
- **THEN** the shared state advances at most once and a recorded stop prevails on later admission.
