## ADDED Requirements

### Requirement: Eligible speaking identities and facing dynamics

A profile SHALL declare eligibility independently of its facing dynamic. Peer ranking, continuity, designated identity or role and a mode-supplied policy MUST share runtime admission and existing work and visibility checks. Continuity MUST require evidence from the current turn. Roles and fallback references SHALL resolve against the roster before activation. A speaking selection MUST NOT grant extra permissions or authority.

#### Scenario: A previous speaker remains relevant

- **WHEN** a resumed session has a previous speaker within the declared continuity margin of the current maximum
- **THEN** that identity can continue, a stronger signal outside the margin can replace it and an interrupted turn cannot publish a new previous speaker.

#### Scenario: Designated speaker availability

- **WHEN** a flow requests no draft from a live designated speaker
- **THEN** the speaker may speak through its authorized sources without fallback.

#### Scenario: A required draft fails or a speaker retires

- **WHEN** a designated speaker is no longer live or fails a contribution the flow requested
- **THEN** an eligible declared replacement may speak with a reported fallback, and otherwise the turn names the unavailable speaker and refuses before a speaking request.

### Requirement: Single selection evidence

Every dispatched speaker choice SHALL emit exactly one speaker-selection event containing the dynamic, fired rule, any fallback and available activation. Completed outputs and journal replay MUST preserve those choices. Hook stops SHALL remain live hook observations without a dispatched selection or interrupted turn trace.

#### Scenario: A stopped selection

- **WHEN** a hook stops an eligible choice
- **THEN** the hook event identifies the speaker and no selection or speaking request follows.

#### Scenario: Independent work choices

- **WHEN** a serialized declaration selects a direct order and a restricted work policy
- **THEN** the same work limits apply during selection and speaking and invalid work statements are refused before activation.
