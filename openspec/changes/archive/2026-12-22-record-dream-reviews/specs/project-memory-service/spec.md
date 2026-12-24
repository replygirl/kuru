# Spec Delta

## ADDED Requirements

### Requirement: Checked read of a candidate's final record

The owner SHALL support a bounded read of the latest named record at a checked open candidate's exact branch, base and head. It SHALL report the immutable parent of the final staged commit only when proved, allowing the existing bounded chain of private reconciliations. The operation MUST NOT create, reopen for writing or resolve a candidate.

#### Scenario: A retained candidate outlives its initiating process
- **WHEN** an attached inspector requests the exact selected record after the initiator stops
- **THEN** the owner returns the captured row and proved parent if available, leaving both the private and live views unchanged

#### Scenario: A selected coordinate changed
- **WHEN** the caller supplies a different head, base, view, scope or resolved branch
- **THEN** the owner refuses the request without substituting another record or creating a writable attachment
