## ADDED Requirements

### Requirement: Definite refusal during joint publication

An owner that refuses an ordinary request for joint admission MUST do so before starting it, and MUST report the refusal separately from a storage failure. A client SHALL NOT treat a refused write as uncertain. Publication SHALL wait for requests that were already admitted, while new requests are refused without waiting.

#### Scenario: Another session writes during publication

- **WHEN** another session sends a write while a dream step or its decision holds admission
- **THEN** the write is reported as not started, and that session can write again once publication settles, without recovery.

#### Scenario: A request is already running

- **WHEN** a dream step starts while an admitted request is still running
- **THEN** the step proceeds after that request finishes and does not cancel the dream.

#### Scenario: An idle owner is asked to retire

- **WHEN** a decision is still pending and no other client is attached
- **THEN** the owner retires, and the next checked open recovers the recorded decision.
