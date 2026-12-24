# Spec Delta

## ADDED Requirements

### Requirement: Per-operation version metadata

The private service SHALL scope attribution to the selected mutation and include it in the operation receipt fingerprint. Concurrent sessions and candidate views MUST NOT share a current writer. A replay with different metadata MUST fail before an unrelated attribution can be reported as accepted.

#### Scenario: Concurrent writers and lost replies

- **WHEN** two views publish with different mode versions or a client loses a reply
- **THEN** the accepted mutations retain their own exact metadata and matching receipt outcomes
- **AND** changing the attributed writer on a retry conflicts with the original receipt

#### Scenario: Evidence is separate from authority

- **WHEN** content or a label resembles a writer record
- **THEN** that content cannot alter attribution, bypass driver checks or create access to a candidate
