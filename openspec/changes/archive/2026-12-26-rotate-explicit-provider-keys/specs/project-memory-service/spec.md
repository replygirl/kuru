## MODIFIED Requirements

### Requirement: Private ledger attribution and settlement proof

Local and attached ledgers SHALL agree on invocation effort, attempt times and results, and session attribution. A settlement replay MUST compare attempted send results and times alongside the invocation outcome. Historical records without timing remain valid. The service SHALL reject incompatible peers before handling the revised private wire and keep ordinary summary reads independent of actor-list generation.

#### Scenario: Retry after losing a reply
- **WHEN** an identical settlement is reconciled and then retried with different times
- **THEN** only the matching evidence resolves. The durable result and session totals remain unchanged.

#### Scenario: Attached actor reporting
- **WHEN** an attached client requests the breakdown after timed and historical calls
- **THEN** the checked service returns the same actor evidence as local storage without prompt, tool or credential material.

#### Scenario: Replay differs only in the observed rejection

- **WHEN** a second settlement supplies the recorded attempt times with a different result for an attempt
- **THEN** it cannot match the original settlement or its proof
- **AND** historical rows and receipts carrying only times retain their previous meaning and encoding
