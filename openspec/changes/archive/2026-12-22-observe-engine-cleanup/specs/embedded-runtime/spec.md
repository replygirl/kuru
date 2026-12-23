# Spec Delta

## ADDED Requirements

### Requirement: Observe bounded engine probe work

A fresh or explicitly configured engine's version probe MUST wait while its bounded output, pipe completion or owned child makes progress. Observed opens SHALL receive these advances. Silence MUST fail the probe and retain custody of the process and private resources through actual cleanup.

#### Scenario: Output arrives across several silence intervals
- **WHEN** the engine emits its version in parts and then closes its pipes and exits successfully
- **THEN** Kuru accepts the exact pinned version under the original byte limits, even if the combined time exceeds one interval

#### Scenario: Silent or malformed engine
- **WHEN** the engine stalls, exceeds either output bound or reports an unexpected version
- **THEN** Kuru refuses activation and preserves its private cleanup and cancellation guarantees
