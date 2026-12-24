# Spec Delta

## ADDED Requirements

### Requirement: Owned serial filesystem work

Serial native file tools SHALL perform checked filesystem work off the async executor. Each operation MUST retain its root, exclusions, exact permission decision and checkpoint identity. Cancellation and cleanup MUST wait for accepted mutations to settle before reporting a turn outcome or releasing their authority. Scheduling MUST preserve the existing serial barriers and introduce no work deadline.

#### Scenario: Unrelated work while a file change is held

- **WHEN** an authorized write reaches a fixture gate on its worker
- **THEN** another part's request and a terminal frame complete before the gate opens, while the next serial mutation remains pending

#### Scenario: Cancellation after dispatch

- **WHEN** the user cancels during an issued file mutation
- **THEN** settlement precedes the turn outcome, committed bytes agree with the matching checkpoint, and no file change runs detached afterwards

#### Scenario: Cancellation before authorization

- **WHEN** a pending file request loses its turn before permission is granted
- **THEN** no mutation starts and no checkpoint claims a change
