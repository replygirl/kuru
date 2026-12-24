## ADDED Requirements

### Requirement: Chronological modeled state

Each new accepted modeled state report SHALL append one immutable report to that project's mode and identity stream in the same write as its current value. Each row MUST name its origin session and turn or operation and its recording time. Current state and timeline SHALL reconcile through the same receipt. Reading a page MUST preserve the existing source identity and revision rules.

#### Scenario: Repeated reports survive a restart

- **WHEN** a part reports the same modeled activation in more than one turn and the writer reconnects after an accepted write loses its reply
- **THEN** the reports each appear once in store order with their own note and origin, and the current value is the last accepted report.

#### Scenario: Existing scalar state

- **WHEN** a project has a report from a version that retained only the current state
- **THEN** that current value remains readable and the timeline contains no invented historical row.

### Requirement: Forget one modeled state report

An explicit authorized forget SHALL remove only the chosen report from the live project stream and advance its revision. If it was the most recent report the same transaction MUST publish the preceding value or a versioned absence if none remains. Earlier revisions SHALL remain intact.

#### Scenario: Repair the current projection

- **WHEN** the person removes a middle report, the latest and then the only remaining report
- **THEN** the first action preserves the current value, the second restores the remaining report, and the third leaves no current report.

#### Scenario: Foreign or missing row

- **WHEN** the selected sequence belongs to another project stream or was already forgotten
- **THEN** the command refuses without changing the current value or a neighboring report.
