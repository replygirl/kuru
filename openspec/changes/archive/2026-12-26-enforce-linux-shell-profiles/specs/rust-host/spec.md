## ADDED Requirements

### Requirement: Early Linux shell dispatch

A Rust host SHALL be able to dispatch the reserved child invocations from the executable before starting threads or user interaction. A host without early Linux dispatch MUST refuse restrictive Linux shell operations before re-entering its normal application. Existing memory-only dispatch and unrestricted commands SHALL continue to work.

#### Scenario: Prepared embedding
- **WHEN** a host invokes the early dispatch function before constructing the async runtime
- **THEN** internal child operations return their own process status and ordinary startup continues only for a regular invocation.

#### Scenario: Existing async host
- **WHEN** the host dispatches memory alone and an approved command requests a restrictive Linux profile
- **THEN** the request fails before child creation and explains why the launch is unavailable.
