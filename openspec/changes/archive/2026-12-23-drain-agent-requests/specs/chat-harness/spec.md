## MODIFIED Requirements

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
- **WHEN** a running service receives its first Unix interrupt, termination or hangup, or Windows interrupt or break
- **THEN** it closes admission and refuses queued and incomplete requests without cancelling accepted work
- **AND** an accepted turn can finish and return its authoritative result before the harness closes

#### Scenario: A second signal arrives while work is draining
- **WHEN** a second supported signal reaches the service before an accepted turn finishes
- **THEN** Kuru signals that turn to cancel, waits for settlement and preserves any already committed answer
- **AND** on both shutdown paths Kuru awaits cleanup before releasing the session and exiting.
