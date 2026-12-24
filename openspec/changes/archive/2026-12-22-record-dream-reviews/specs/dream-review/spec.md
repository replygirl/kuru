# Spec Delta

## ADDED Requirements

### Requirement: Validated dream reports retain completion evidence

After whole-dream validation the runtime SHALL append its existing report with the session, mode, original candidate creation identity, base, staged parent and actual developmental movement. Dreams MUST still attempt immediate checked publication. Earlier reports, partial work, uncertain transitions and evidence from a different branch, revision or mode MUST NOT qualify as proof of completion.

#### Scenario: A staged dream remains open
- **WHEN** the process stops after the final validated report is committed and before promotion
- **THEN** checked inspection can distinguish that exact completed work from a branch interrupted before the report

#### Scenario: An earlier report is inherited or a later write intervenes
- **WHEN** a new candidate includes an older live report or the reported candidate gains an unrelated private commit
- **THEN** the inherited or displaced report cannot authorize any decision

### Requirement: Bounded read-only dream projections

Runtime review SHALL provide revision-pinned pages of live dreams and typed details for the selected exact candidate. Each recorded detail SHALL expose additions, retirements, moved stages, sanitized refusal reasons and summary counts where available. Projections MUST omit instructions, private deliberation, summaries, raw provider errors and mutation capabilities.

#### Scenario: A human reviews the recorded decisions
- **WHEN** a dream changes the pool, advances a stage or refuses a proposal
- **THEN** the projection reflects the recorded outcomes and count without issuing provider requests or exposing private content

#### Scenario: A previous report lacks metadata
- **WHEN** a live page includes a report from before completion evidence was recorded
- **THEN** the runtime reports only known fields, with no invented session or developmental transitions

#### Scenario: A selected candidate has no inspectable report
- **WHEN** the checked state is uncertain, resolved or missing, or the selected record is malformed
- **THEN** inspection preserves that distinction without claiming promotion, abandonment or completion
