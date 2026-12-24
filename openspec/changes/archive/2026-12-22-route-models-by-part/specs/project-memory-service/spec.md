# Spec Delta

## ADDED Requirements

### Requirement: Private ledger attribution and settlement proof

Local and attached ledgers SHALL agree on invocation effort, attempt timing and session attribution. A settlement replay MUST compare timing evidence alongside outcome. Historical records without timing remain valid. The service SHALL reject incompatible peers before handling the revised private wire and keep ordinary summary reads independent of actor-list generation.

#### Scenario: Retry after losing a reply
- **WHEN** an identical settlement is reconciled and then retried with different times
- **THEN** only the matching evidence resolves. The durable result and session totals remain unchanged.

#### Scenario: Attached actor reporting
- **WHEN** an attached client requests the breakdown after timed and historical calls
- **THEN** the checked service returns the same actor evidence as local storage without prompt, tool or credential material.
