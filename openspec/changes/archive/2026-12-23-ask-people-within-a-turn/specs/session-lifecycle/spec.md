## ADDED Requirements

### Requirement: Preserve the public exchange with the asking part

Kuru SHALL persist the question, its part identity and the person's answer or dismissal on the checked pending public turn before continuing with the result. It MUST retain ordering and settlement across interruption, resume, fork and exact retry. Later part access SHALL follow the mode's public visibility.

#### Scenario: One ordered exchange

- **WHEN** a person responds during work
- **THEN** the reopened transcript names the asking part, question and response in their original place, separately from added prompts
- **AND** private reasoning, external protocol forms and synthetic composer history entries are absent

#### Scenario: Reconciliation and replay

- **WHEN** the reply to an exchange checkpoint is lost or a completed turn is retried
- **THEN** the exact persisted evidence can confirm the exchange without repeating the prompt
- **AND** missing or changed proof cannot authorize continuation or overwrite another pending node

#### Scenario: Old and new records

- **WHEN** the store holds both earlier additions and question exchanges
- **THEN** older records retain their existing interpretation and an invalid exchange fails closed
