# Spec Delta

## ADDED Requirements

### Requirement: Inbound A2A turn lifetime

An accepted A2A SendMessage turn SHALL run to completion, cancellation or reported failure without an elapsed-time cap. Loss of the caller MUST cancel only its own turn. The runtime SHALL keep ownership while accepted work settles, preserve authoritative completed answers and never replay possibly dispatched effects automatically.

#### Scenario: Continued progress
- **WHEN** a turn produces provider events across more than ten minutes of elapsed time
- **THEN** the original caller receives the settled answer under its request ID

#### Scenario: Caller disconnects
- **WHEN** an admitted caller disconnects before its answer
- **THEN** its cancellation reaches the controlled turn and cleanup runs once before another turn can use the harness

#### Scenario: Cancellation before admission
- **WHEN** a request is cancelled while another turn owns the harness
- **THEN** it never dispatches and it leaves the active turn untouched

#### Scenario: Ingress shutdown
- **WHEN** the service receives its shutdown signal
- **THEN** it cancels active work, waits for settlement and prevents queued requests from dispatching
