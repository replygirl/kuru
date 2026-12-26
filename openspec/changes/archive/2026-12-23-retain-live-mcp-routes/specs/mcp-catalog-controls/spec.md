## ADDED Requirements

### Requirement: Retain only confirmed live MCP routes

Kuru SHALL distinguish the last complete listing in a running alias from its private catalog cache. Retaining live tools after a failed refresh MUST require the same active stdio worker or HTTP session, matching workspace and credential context and the exact published routes. This exception MUST NOT turn disk metadata into authority.

#### Scenario: The alias loses its prior session or authority

- **WHEN** a subsequent listing cannot establish a complete new catalog after session loss or a validated credential change
- **THEN** the process MAY display known entries as stale and MUST refuse their calls until a complete live listing succeeds
- **AND** cache reads still reject mismatched authority, and explicit logout or inability to establish authorization cannot revive a prior listing

#### Scenario: Failure after partial progress

- **WHEN** a refresh gets one valid page then a checked listing failure while the preceding live session and routes are intact
- **THEN** exactly the last complete live set stays available and no unverified page is persisted, offered or routed

#### Scenario: Prior names can be shown only for inspection

- **WHEN** the running process can safely display only names after an authority change or after a listing exceeded its retained metadata budget
- **THEN** these names appear only to the person and do not enter provider offers or hook identity selection
