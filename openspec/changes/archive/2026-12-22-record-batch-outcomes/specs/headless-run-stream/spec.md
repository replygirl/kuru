# Spec Delta

## ADDED Requirements

### Requirement: Public batch outcomes

Run SHALL report settled tool outcomes individually, including cancellation, unstarted work and uncertain effects. Successful final JSON SHALL preserve the existing TurnOutput and event shape. On failed or interrupted batches, `--json` SHALL make public outcome metadata available without emitting a fabricated answer or disclosing private receipts. Signal handling MUST retain owned cleanup and bounded delivery under blocked output.

#### Scenario: JSON reports a partial batch

- **WHEN** the user stops a JSON run after one call succeeds and another is interrupted
- **THEN** when output is writable the run reports the distinct public outcomes, without private receipt bodies or a successful answer, and preserves the interruption exit code
