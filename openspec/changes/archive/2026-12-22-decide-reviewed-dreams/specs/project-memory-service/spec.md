# Spec Delta

## ADDED Requirements

### Requirement: Reattach an exact validated dream

A writable main session SHALL be able to recover a checked handle for an open candidate from its retained creation UUID and exact reviewed coordinates. Recovery MUST validate the store-bound branch identity and selected base and head. It MUST NOT infer an ID, retry creation, grant authority to an inspector or clear an earlier mutation fence.

#### Scenario: Original client stopped
- **WHEN** a later writer holds the original creation evidence and an exact open selection
- **THEN** authenticated lookup returns the existing checked candidate, sharing the caller's transition and recovery boundary

#### Scenario: Selection or authority is insufficient
- **WHEN** an inspector, another store or a caller with a missing or stale identity tries to recover a candidate
- **THEN** no writable view is returned and no ref changes
