# Spec Delta

## MODIFIED Requirements

### Requirement: Readiness wait bounded by owner progress

Under the maintainer's 2026-10-02 ruling, the elected starter MUST await its own owner's authenticated readiness while that owner's tagged activity advances. From spawn, `startup_timeout_secs` SHALL limit silence, including during individual engine starts. Its value, range and parse stay unchanged. The starter MUST NOT cap total time, retry the start, kill, replace or signal the owner.

#### Scenario: Only own progress renews readiness
- **WHEN** the starter polls during an open
- **THEN** it uses its own monotonic time at the first observation of changed stages, progress count or failing mark. A missing, foreign, unreadable or unchanged record never renews the wait.

#### Scenario: Distinct readiness failures
- **WHEN** the starter returns one of the four readiness failures below
- **THEN** it reports a typed error with a distinct leading text that is no prefix of another, uses the record's stage names and excludes paths, tags and tokens from progress details. Silence reports the advances and time since the last change followed by the client phase split.

#### Scenario: A progressing engine takes several windows
- **WHEN** an owned Dolt start passes its previous total interval while securing the lease, verifying the data directory and completing bootstrap work
- **THEN** completed steps advance only this open's count and allow startup to finish. A poll, timer, foreign listener or repeated attempt cannot renew the wait.

#### Scenario: Advancing owner is waited for
- **WHEN** the owner's record changes at least once in every `startup_timeout_secs` window and the owner becomes ready several windows after spawn
- **THEN** the starter attaches to that owner without error

#### Scenario: Stalled owner is abandoned naming its stage
- **WHEN** the owner's record last changed while naming a stage and then stays unchanged for `startup_timeout_secs`
- **THEN** the starter fails with `memory service readiness deadline exceeded`, naming that stage and a time since progress of one window, and the owner is not killed

#### Scenario: Exited owner fails at once
- **WHEN** the owner exits before readiness after the starter read its record naming a stage
- **THEN** the starter fails at the poll that observes the exit with `memory service exited before readiness`, the exit status and that stage, without waiting for the window

#### Scenario: Retired record fails at once
- **WHEN** a record the starter has read is retired before the starter attaches while the owner process remains alive
- **THEN** the starter fails at the poll that finds the record gone with `memory service ended its open before readiness`, naming the last stage seen, without waiting for the window

#### Scenario: Failing owner fails at once with its reason
- **WHEN** the owner marks its open failing with a reason before closing its engine, and its record carries that mark
- **THEN** the starter fails at the poll that reads that record with `memory service open failed before readiness`, naming the reason and the last stage seen, without waiting for the engine reap or the window

#### Scenario: Silent owner is abandoned one window after spawn
- **WHEN** the owner stays alive and never publishes a record
- **THEN** the starter fails with `memory service readiness deadline exceeded` one `startup_timeout_secs` after spawn, naming no stage
