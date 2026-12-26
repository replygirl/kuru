## ADDED Requirements

### Requirement: A single exchange on an open matter

A declared relationship conflict MAY set `single_exchange` to true. The option SHALL be available to every mode. An omitted or false value MUST preserve the ordinary limits. An existing declaration that omits the option MUST keep its mode generation.

#### Scenario: A mode limits exchanges

- **WHEN** a relationship declares the option and the mode is serialized and inspected
- **THEN** the effective rule keeps the selected value
- **AND** the policy changes no permission to contact a peer, act on the workspace or settle the matter

#### Scenario: An incompatible value

- **WHEN** the statement uses an unknown field or a non-boolean choice
- **THEN** the declaration is rejected at that statement before any turn
