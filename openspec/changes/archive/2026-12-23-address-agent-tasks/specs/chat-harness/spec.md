## MODIFIED Requirements

### Requirement: Inbound A2A turn lifetime

An accepted A2A SendMessage turn SHALL run to completion, cancellation or reported failure without an elapsed-time cap. Loss of a synchronous direct caller MUST cancel only its own turn. An explicitly detached task MUST remain addressable after caller loss. The runtime SHALL keep ownership while accepted work settles, preserve authoritative completed answers and never replay possibly dispatched effects automatically.

#### Scenario: Continued progress
- **WHEN** a turn produces provider events across more than ten minutes of elapsed time
- **THEN** the original caller receives the settled answer under its request ID

#### Scenario: Caller disconnects
- **WHEN** an admitted synchronous direct caller disconnects before its answer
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

#### Scenario: Detached task still running

- **WHEN** an admitted caller requests an immediate task and leaves before settlement
- **THEN** the service retains that task through ordinary shutdown and accepts a second signal to cancel it before releasing ownership.

## ADDED Requirements

### Requirement: Journal-backed A2A tasks

The authenticated listener SHALL support GetTask, ListTasks, CancelTask and immediate task returns after durable admission. It MUST bind each task to the project, client conversation, message and exact root or part endpoint. Only matching ingress turns qualify. Completed output requires an authoritative ended journal. Interrupted or unresolved work MUST retain its status and possible external effects through restart without automatic resend.

#### Scenario: Read and stop while the model is busy

- **WHEN** a caller reads or cancels an admitted task during inference
- **THEN** the call can reach the task independently of the running harness guard and cancellation reports the settled outcome before accepting fresh work.

#### Scenario: An inaccessible task

- **WHEN** a caller requests a local turn, an unknown identity or a different endpoint's task
- **THEN** the service reports task not found. Missing credentials are rejected before any lookup. Cancellation of a terminal task returns task not cancelable.

#### Scenario: Filtered discovery

- **WHEN** matching tasks have identical status times among unrelated project state
- **THEN** newest-first, cursor-based pages retain a stable identity tie-break, correct filtered total and bounded ordered histories from one committed revision per response.

#### Scenario: Restart after final or uncertain work

- **WHEN** the server restarts after completed, cancelled or unconfirmed work
- **THEN** each task exposes only its own authorized public status and result. Unconfirmed dispatch remains explicit and no read restarts a turn.
