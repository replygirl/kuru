# Spec Delta

## ADDED Requirements

### Requirement: Declarative consolidation and development

Modes MAY declare an ordered consolidation plan and deterministic development steps. Kuru SHALL validate static declarations before opening a candidate and the effective plan against that candidate's captured topology before mutation or provider work. Development MUST depend only on declared, bounded, scope-checked observations. Rules MAY select a plan and advance stages, never change membership, authority or budgets.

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

A changed development record SHALL be published only with the checked dream candidate. Other policies MAY read committed stages and MUST independently validate their own decisions. Undo SHALL restore membership and prior stages together in one compensating revision whenever either changed. Earlier membership-only undo, summaries, notes and later conversations MUST remain usable.

#### Scenario: Promotion, cancellation and restore

- **WHEN** an alternate mode stages a development change, with or without a roster change
- **THEN** cancellation exposes no partial state, checked moved-base reconciliation preserves unrelated work and reopening after promotion sees the committed decision
- **AND** undo restores the prior policy decision and active membership without deleting history or dream summaries.

#### Scenario: Reference behavior

- **WHEN** a reference mode consolidates
- **THEN** its participants, order, prompt, phase, proposal limit, offered tools and namespace strings retain their approved behavior.
