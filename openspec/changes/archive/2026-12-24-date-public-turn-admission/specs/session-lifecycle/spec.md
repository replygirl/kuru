## ADDED Requirements

### Requirement: Durable public admission time

The managed store SHALL record its UTC time at fresh admission of a public user turn or shell evidence. The original entry SHALL retain that time across interruptions, added input, settlement, forks and retries. An earlier record without a time SHALL remain readable and undated.

#### Scenario: A request outlives its process

- **WHEN** a request is admitted, interrupted, resumed and settled
- **THEN** checked transcript reads after restart retain its original time and a fork reads the same time
- **AND** later additions and a linked continuation do not create a second user admission

#### Scenario: Old public history remains available

- **WHEN** an undated public entry is read or an older pending turn settles
- **THEN** no clock, commit date or related turn supplies a guessed time
- **AND** a malformed new envelope fails the checked read

#### Scenario: Explicit shell evidence

- **WHEN** a completed shell command joins a public transcript
- **THEN** its own admission is dated and its existing role, redaction and ordering remain unchanged
