# Spec Delta

## ADDED Requirements

### Requirement: Startup observes verified engine progress

An owned engine start MUST wait through advancing bootstrap and opening pool work. Each stalled phase MUST fail or close its stalled connection under its existing safeguards. A progress report MUST NOT authorize access or replace an authenticated final response. The supervisor MUST retain its lifecycle lease until the owned Dolt process has been reaped.

#### Scenario: Observed private startup
- **WHEN** an opener requests progress over its private supervisor channel
- **THEN** only increasing completion counts extend the readiness wait. A repeated, malformed or decreasing count is refused. Requests without this option retain one terminal response.

#### Scenario: Foreign or silent engine
- **WHEN** a reserved port is taken by another listener, or the owned engine stalls
- **THEN** an unverified connection cannot extend startup. Only an owned premature exit with the precise port collision diagnostic permits a bounded retry. The failure retains the last relevant mismatch or stalled phase.

#### Scenario: Opening authentication
- **WHEN** readiness consumed most of a window before the initial authenticated probe or an opening pool starts
- **THEN** the completed step allows a fresh startup window. An authored identity rejection remains terminal and ordinary post-open pool budgets are unchanged.

#### Scenario: Startup cancellation
- **WHEN** the parent disappears or the private channel fails
- **THEN** the supervisor cleans up its owned child before releasing its lease, without treating a prior progress count as readiness.
