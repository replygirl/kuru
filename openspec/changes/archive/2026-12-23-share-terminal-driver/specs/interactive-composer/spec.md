## ADDED Requirements

### Requirement: Shared waiting order
The composer SHALL track its editable drafts by their control identities and expose the shared order with sender attribution. A client MUST NOT receive another sender's waiting text, gain a command path by submitting text or edit an entry that has already been claimed.

#### Scenario: Add or queue with an attached writer
- **WHEN** the terminal and an authorized writer submit during a turn
- **THEN** both see a consistent order, only eligible additions can join the turn and each remaining entry receives at most one admission.

#### Scenario: Stop waiting
- **WHEN** a turn fails or is cancelled with waiting input from several clients
- **THEN** the terminal recovers only its own unsent drafts and each other client receives the disposition of its own submissions.
