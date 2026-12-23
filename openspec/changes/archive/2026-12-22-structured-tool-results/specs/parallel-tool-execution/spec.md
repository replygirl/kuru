# Spec Delta

## ADDED Requirements

### Requirement: Share context across proposed calls

The runtime SHALL size results of a batch against the resolved request budget, accounting for required input and output reserve. Each call MUST have a deterministic allowance independent of completion order and a bounded result under its own identity. The ordinary context preflight SHALL still decide whether mandatory input fits.

#### Scenario: Several oversized results share a small window

- **WHEN** the part requests several large results and the next request has room for required fields and bounded receipts
- **THEN** all calls have valid results on that continuation without dropping calls, rerunning a tool or spending the output reserve
