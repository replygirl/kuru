# Spec Delta

## ADDED Requirements

### Requirement: Source update and notice progress

A native source update SHALL observe output from either stream even after its diagnostic prefix fills, pipe completion and owned cleanup advancement. Idle limits MUST bound stalled work without imposing a total build duration. A release notice SHALL bound read inactivity and response bytes. No progress event establishes a successful exit, artifact identity or publication.

#### Scenario: Long build

- **WHEN** successive output arrives inside each idle interval while total elapsed time exceeds one interval
- **THEN** the application waits for command completion and performs the same exit and artifact checks

#### Scenario: Quiet build

- **WHEN** a source build stops making progress before it exits
- **THEN** the application reports the stall, preserves process ownership through cleanup and does not publish an update

#### Scenario: Incremental notice

- **WHEN** a bounded notice arrives across multiple idle intervals with activity in each
- **THEN** the complete response is evaluated under the normal manifest rules
