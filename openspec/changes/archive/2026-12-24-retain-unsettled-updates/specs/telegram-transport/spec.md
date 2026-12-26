# Spec Delta

## ADDED Requirements

### Requirement: Ordered confirmation during follow-up input

The Telegram inbox SHALL confirm only the contiguous prefix of explicitly settled updates. It MUST admit later input within the bounded page while an earlier delivery waits, without acknowledging either past a gap. A new receiver SHALL begin without a stored offset.

#### Scenario: Approval while a message waits

- **WHEN** a poll repeats the outstanding delivery followed by a new update
- **THEN** return the new update once and require its explicit settlement
- **AND** never advance past the outstanding delivery before both settle.

#### Scenario: Full, stale or inconsistent window

- **WHEN** the page fills, a confirmation is out of order or the repeated prefix differs
- **THEN** expose the blocked or invalid operation without losing an unsettled update
- **AND** discard unsafe offsets before processing a changed sequence.

#### Scenario: Changed numbering or outage

- **WHEN** polling starts, an empty page confirms a batch, the clock moves backward or a confirmation offset ages a full day
- **THEN** use zero for the next poll so a lower new sequence remains available
- **AND** a failed poll cannot progress the confirmed prefix.
