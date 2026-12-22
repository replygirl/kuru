# Spec Delta

## MODIFIED Requirements

### Requirement: Serialized cancellable dream ownership

The managed memory owner SHALL admit at most one active dream lease per project. The lease MUST span candidate inference and its explicit promotion or resolution boundary, MUST NOT hold a SQL transaction, pool connection or ordinary mutation guard across provider work, and MUST release after cancellation, client disconnect or terminal resolution so another dream can proceed. Ordinary conversation memory operations MUST remain available while the lease is held.

#### Scenario: Concurrent dreams serialize without blocking chat
- **WHEN** one dream holds the project dream lease and a second dream and an ordinary conversation write are attempted
- **THEN** the second dream waits cancellably without an aggregate age limit while the conversation write can settle, and the second dream begins only after the first lease releases.

#### Scenario: Cancellation releases dream ownership
- **WHEN** a local dream future is cancelled or a remote dream attachment disconnects while holding the lease
- **THEN** the owner releases that exact lease without replaying candidate work and a later dream can acquire it.

#### Scenario: A lease outlasts the former acquisition limit
- **WHEN** a progressing dream holds the project lease beyond 660 seconds
- **THEN** other dreams remain serialized. Actual acquisition failure, loss of the checked connection or cancellation ends a waiter without granting it ownership.
