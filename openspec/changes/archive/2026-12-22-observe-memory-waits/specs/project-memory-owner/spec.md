# Spec Delta

## MODIFIED Requirements

### Requirement: Attachment-bound idle cleanup

The owner SHALL retain the engine through every attachment and accepted operation. Once empty, it SHALL close immediately after authenticated handoff, starter departure or starter silence. It SHALL stop accepting and retire the endpoint and activity record, close the store and reap Dolt before releasing the owner lock. Pre-handoff failure SHALL follow the tagged activity record failure ordering.

#### Scenario: Last client disconnects
- **WHEN** the last attached client disconnects after the starter has attached and no accepted operation remains
- **THEN** the owner begins shutdown without waiting, retires its endpoint, and releases its owner lock only after owned Dolt cleanup

#### Scenario: Owner starts before its starter attaches
- **WHEN** a new owner has published its endpoint and another client attaches and detaches while the starter is still waiting
- **THEN** the owner keeps serving until its starter attaches within the startup budget, and the starter attaches to that same generation

#### Scenario: Client work outlasts other clients
- **WHEN** one attachment still holds the dream lease or has an accepted operation in flight and every other attachment has released
- **THEN** the owner keeps its engine until that attachment releases and the operation settles

#### Scenario: Cancelled call on a running client
- **WHEN** a running writable client's request is cancelled and it was that client's only connection
- **THEN** a running writable client keeps at least one authenticated attachment across the cancellation or request failure, without resending, so its next request succeeds on the same generation unless it loses its only attachment as described below

#### Scenario: Activity record retired before the store closes
- **WHEN** an owner begins shutdown after its starter has attached, after starter departure or silence, or on a failure it could not mark
- **THEN** the record is retired by rename then removal, after the endpoint retires and before the store closes, only while the owner still holds its owner lock, and the name is free for a successor at once.

#### Scenario: Starter leaves before attaching
- **WHEN** the elected starter exits or closes its private lifetime pipe before presenting its token
- **THEN** the owner retires once empty, without waiting for the startup window, cutting off a peer or using the pipe as proof of attachment.

#### Scenario: Unreached owner lacks a departure signal
- **WHEN** a legacy starter has no lifetime channel or a live starter stalls before attaching
- **THEN** the owner waits at most the startup silence budget measured from publication before retiring once empty. Unrelated clients cannot renew this wait.

#### Scenario: A running client loses its only attachment
- **WHEN** the owner closes that connection, refuses a replacement and ends the abandoned connection at its operation timeout before the next request, or the cancelled request is dropped outside an async runtime with no replacement
- **THEN** the owner MAY retire. The next request SHALL report a truthful connection error without retrying to hide it.

#### Scenario: Sequential reopen cost
- **WHEN** a new command starts after immediate owner retirement
- **THEN** it pays for a fresh start. In the retirement baseline on macOS arm64 release builds (10 samples, Ubuntu figure pending CI), median whole-command reopen including existing-project open and demo turn took 1.207 s immediately after close and 1.050 s after predecessor exit. Median close took 71 ms.
