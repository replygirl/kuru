# Spec Delta

## ADDED Requirements

### Requirement: Active generation and writer follow the admitted work

Each runtime content mutation for a mode SHALL use the active generation, originating project, selected session and admitted turn when applicable. An actor write SHALL carry the acting ID and digest of the instruction used. Every runtime-owned write SHALL remain distinguishable, including markers committed with an actor message. Attribution MUST NOT change provider requests, actor grants, private visibility or tool authority.

#### Scenario: Concurrent modes and delayed work

- **WHEN** two sessions under one checked owner write from different modes or generations
- **THEN** each revision identifies its own mode, writer and originating session
- **AND** cancellation, a late tool receipt or a subsequent switch does not apply the previous turn to unrelated work
- **AND** a missing generation refuses new work without changing history or consuming staged publication

#### Scenario: Exact actor evidence

- **WHEN** a part or relationship contributes a note, reply, state report or summary
- **THEN** its writer carries the digest of the part instruction or the actual relationship identity text used for that work
- **AND** runtime records carry no actor identity and generated relationship wording is never copied to metadata

#### Scenario: Public response

- **WHEN** a turn publishes a public answer and the runtime checkpoint in one revision
- **THEN** the final answer names its responding actor and the journal, session and edge updates name the runtime
- **AND** a generated empty-response notice names only the runtime

#### Scenario: Candidate and operation boundaries

- **WHEN** a dream publishes actor notes and runtime changes on its candidate
- **THEN** promotion retains those writers and undo leaves the promoted evidence in history
- **AND** metadata never grants access and an operation label cannot supply a forged record even without a writer
