## ADDED Requirements

### Requirement: Review MCP questions before turn admission

A local person preparing an explicitly selected MCP prompt or resource SHALL have the same private form and link review as during a tool exchange. A permission decision MUST remain distinct from the question. Prepared content SHALL enter a turn only on successful completion under the originating draft.

#### Scenario: Complete one local selection

- **WHEN** the selected server asks the local person for a field and the person confirms it
- **THEN** only the checked final input is eligible for the turn, with no question response or request state in draft history or provider messages.

#### Scenario: Cancel before preparation

- **WHEN** the user dismisses a question or the terminal disconnects during review
- **THEN** the selection supplies no turn and no outstanding question remains available on another submission.
