## ADDED Requirements

### Requirement: Verify clipboard reads in an isolated display

Linux jobs running the platform clipboard fixture SHALL provide an isolated virtual X display. Delivery SHALL keep test-only display programs out of installation and application startup.

#### Scenario: Concurrent native verification

- **WHEN** Linux verification exercises the clipboard
- **THEN** the fixture uses its own display and does not rely on a login desktop or another job's selection

#### Scenario: Missing display prerequisites

- **WHEN** a native verification environment lacks the required virtual display
- **THEN** the fixture fails visibly with the missing prerequisite instead of counting a skipped read as native evidence
