# Spec Delta

## MODIFIED Requirements

### Requirement: Declarative consolidation and development

Modes MAY declare an ordered consolidation plan and deterministic development steps. Kuru SHALL validate static declarations before opening a candidate and the effective plan against that candidate's captured topology before mutation or provider work. Development MUST depend only on declared, bounded, scope-checked observations. Rules MAY select a plan, advance stages and apply checked roster effects. Rules MUST NOT grant authority or raise budgets.

#### Scenario: Replay and scope

- **WHEN** a declared rule evaluates the same observations and earlier stages twice
- **THEN** the selected plan and stages match, including when the condition depends on elapsed time
- **AND** unknown inputs, undeclared authors, invalid stages and malformed or cross-scope findings are rejected before use.

#### Scenario: Inactive participant

- **WHEN** a statically valid effective plan names a part absent from the captured active membership
- **THEN** Kuru refuses the plan before a dream request or candidate write.

#### Scenario: Structured findings

- **WHEN** an authorized part records a declared finding during a turn or a dream
- **THEN** the next eligible evaluation receives a checked structured observation without private prose
- **AND** the runtime rejects undeclared codes and any attempt to supply another actor's identity.

### Requirement: Development remains candidate-owned

A changed development record SHALL be published only with the checked dream candidate. Other policies MAY read committed stages and MUST independently validate their own decisions. Undo SHALL restore affected membership, prior stages, learned values and consumed observations together in one compensating revision when development changes. Earlier membership-only undo, summaries, notes and later conversations MUST remain usable.

#### Scenario: Promotion, cancellation and restore

- **WHEN** an alternate mode stages a development change, with or without a roster change
- **THEN** cancellation exposes no partial state, checked moved-base reconciliation preserves unrelated work and reopening after promotion sees the committed decision
- **AND** undo restores the prior policy decision and active membership without deleting history or dream summaries.

#### Scenario: Reference behavior

- **WHEN** a reference mode consolidates
- **THEN** its participants, order, prompt, phase, proposal limit, offered tools and namespace strings retain their approved behavior.

#### Scenario: Stage and membership advance together

- **WHEN** a stage forms a peer, changes a role or moves a peer into dormancy or archival
- **THEN** all affected data becomes visible only on checked promotion and inactive peers cannot participate
- **AND** undo preserves conversations, later live revisions and archived identities, including when a stage is reached again.

## ADDED Requirements

### Requirement: Experience adjusts the next admitted turn

Each fresh scoped observation SHALL apply at most one declared increment per matching parameter in a dream. A subsequent turn SHALL apply the committed values to current activation and participation within the remaining mode and runtime limits. The runtime MUST NOT treat a learned value as independent evidence of activation, eligibility, permission or authority.

#### Scenario: Repeated observations and a stable roster

- **WHEN** distinct recorded findings increase an activation threshold to its limit
- **THEN** the later speaking decision changes with identical reports and membership
- **AND** another dream without a new finding leaves the threshold unchanged.

#### Scenario: Other restrictions still hold

- **WHEN** learned values interact with a condition, a priority, a dormant actor or an explicit target
- **THEN** all existing admission rules, eligibility checks, precedence and ability limits continue to apply.

#### Scenario: Replayed work

- **WHEN** a person retries an already settled turn after development
- **THEN** the returned events are unchanged and no provider request, movement or repeated observation occurs.
