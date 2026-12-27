## ADDED Requirements

### Requirement: Worker requests and actual provider attempts

The ledger SHALL admit and settle each worker inference under the originating turn, session and part, using the selected model and price terms. Every provider attempt, including a retry, MUST pass a per-worker request bound before dispatch. Cancellation MUST settle an admitted request with observed usage intact.

#### Scenario: Retry inside a worker

- **WHEN** a provider retries a worker call after a transient error or credential rotation
- **THEN** every send spends an attempt and the cap prevents another send
- **AND** the worker reports reaching the cap and its ledger entry retains the attempts already made

#### Scenario: Cancel with usage

- **WHEN** the turn is cancelled after a worker reports usage and before its answer arrives
- **THEN** the worker dispatch settles as cancelled and its usage appears once in the originating session and part totals
