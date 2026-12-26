## ADDED Requirements

### Requirement: Interrupted runtime state

A session driver MUST refuse new authority and report an error when interrupted access leaves admission, input or receipt state uncertain. Existing effects MUST retain their recovery obligations. A poisoned lock MAY be recovered only when every intermediate value remains valid, including during cancellation and shutdown.

#### Scenario: Control state becomes uncertain

- **WHEN** a shared driver transition poisons its state
- **THEN** the driver withholds further admission, releases waiting reviews and reports the interrupted state after owned cleanup

#### Scenario: Interrupted tool settlement

- **WHEN** a settlement lacks its exact proposal or admission
- **THEN** no unrelated receipt is consumed and the interrupted batch remains subject to checked recovery

#### Scenario: Replaceable progress

- **WHEN** a failed operation poisons the lock for an individually valid progress snapshot
- **THEN** the driver can still retire the snapshot without unwinding
