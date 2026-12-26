## ADDED Requirements

### Requirement: Coordinated surface input

The host SHALL admit at most one turn and order later prompts in one bounded queue. The original surface MAY grant or revoke drive access for an exact connected client. Attached observers MUST NOT self-authorize. Public snapshots MUST identify queued submissions and their origin without revealing draft text. Admission SHALL transfer ownership to the driver until settlement, even on last disconnect. Cancellation MUST name the active turn and MUST preserve an authoritative completed result.

#### Scenario: More than one writer
- **WHEN** two authorized surfaces submit during one running turn
- **THEN** they observe the same order and accepted turns run once in that order.

#### Scenario: Cancellation or failure
- **WHEN** the active turn is interrupted or fails
- **THEN** only each sender receives disposition of its own unsent prompts and a late cancellation cannot interrupt a successor.

#### Scenario: Departure
- **WHEN** an attached writer detaches or loses drive access
- **THEN** its waiting entries leave the queue and an admitted turn continues.

#### Scenario: Added input
- **WHEN** an authorized client names the active turn and adds input
- **THEN** the runtime applies the existing checked request boundary, promoting unconsumed input ahead of the ordinary queue on success and returning it on interruption.
