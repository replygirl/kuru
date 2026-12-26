# Channel admissions

## ADDED Requirements

### Requirement: Restricted channel admission

The in-process host SHALL accept a checked delivery identity and source with one ordinary prompt under an existing session driver. It MUST preserve permission and hook checks, deny unoffered reviews and keep delivery text out of local command expansion and composer history.

#### Scenario: One delivery reaches the same driver twice

- **WHEN** the same delivery arrives with the same conversation, prompt and ordered images after a completed attempt
- **THEN** the driver returns the recorded answer without repeating provider or tool work
- **AND** a changed input or a local request reusing the identified turn cannot substitute for that delivery.

#### Scenario: Plain data from the channel

- **WHEN** a channel prompt starts with a command prefix
- **THEN** the ordinary turn receives the literal text and any supplied image through checked admission
- **AND** it creates no terminal command, local prompt history entry or human question responder.

#### Scenario: One named decision

- **WHEN** this surface has an eligible tool reviewer and an unresolved ask
- **THEN** it can allow that displayed request once or deny it
- **AND** a stale, different, session or persistent decision has no effect, even for a person with drive rights.

#### Scenario: No eligible surface

- **WHEN** no eligible approver can review a tool call or a new instruction requires trust
- **THEN** the evaluator keeps the existing required-review outcome
- **AND** no instruction review reaches the channel.
