## ADDED Requirements

### Requirement: Private reported states

A mode MAY explicitly let an identity read a bounded window of its own past modeled state. The actor grant MUST enforce the named identity, project, mode, view and visibility rules before reading. The runtime SHALL account for those rows in the request budget and keep the timeline out of peer history, public conversation, activity records and inherited directory context.

#### Scenario: Withheld reports

- **WHEN** the same identity requests context under an authorized and a withheld grant
- **THEN** its prior reports can enter the first request only, and neither request includes another identity's timeline.

### Requirement: Selection from declared recent evidence

Only an explicit activation rule MAY read retained reports for selection. It SHALL combine a bounded window of completed evidence in this mode and session with the same participant's current evidence. A missing current report MUST remain absent. The built-in modes SHALL preserve their existing selection and request inputs.

#### Scenario: Different choices for the same turn

- **WHEN** earlier reports and two current reports favor different speakers
- **THEN** a declared recent-report rule can change the choice while a current-only rule continues to rank current reports.

#### Scenario: Ineligible past evidence

- **WHEN** a prior report belongs to a different session, another mode or an interrupted turn
- **THEN** that report contributes no historical weight to the selection.
