# Spec Delta

## ADDED Requirements

### Requirement: Isolated ring writer

Diagnostic emitters SHALL hand off bounded redacted records without performing synchronous ring I/O on the turn executor. The writer SHALL keep order within the bounded ring, retain checked ownership through its final drain and expose failures at the existing cleanup boundary.

#### Scenario: Shutdown while records are pending

- **WHEN** the runtime has finished emitting observations and the writer still has pending records
- **THEN** cleanup settles accepted records under the ring's storage limits and reports a write failure before releasing the writer lease
