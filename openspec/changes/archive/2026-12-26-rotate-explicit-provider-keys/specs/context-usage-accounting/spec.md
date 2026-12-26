## ADDED Requirements

### Requirement: Report the provider and outcome of each inference attempt

The usage ledger SHALL retain each measured inference attempt's fixed outcome and elapsed time under its invocation's configured provider. The detailed cost projection SHALL identify the service and distinguish rejections from answered calls. Kuru MUST exclude credentials, their variable names and remote diagnostic content from attempt records and presentation.

#### Scenario: Several requests produce one answer

- **WHEN** a provider rejects three dispatches before another configured key returns a completion
- **THEN** the ledger has four ordered attempts under one invocation and the cost view reports the rejections and the provider that answered
- **AND** usage and pricing accrue only from actual observations

#### Scenario: A transport is interrupted

- **WHEN** the provider call ends without a terminal transport outcome
- **THEN** the recorded attempt remains unconfirmed and cannot authorize a replay
- **AND** an old duration without outcome evidence remains readable without implying success
