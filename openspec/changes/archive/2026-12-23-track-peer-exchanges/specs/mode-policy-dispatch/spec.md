## ADDED Requirements

### Requirement: Bounded answers between named peers

A declared exchange SHALL allow at most one question in an ordinary turn. Only its designated live recipient with the current receipt can answer. A reply to another destination or with another kind SHALL leave the question open. Only a requested and authorized first repair may repeat it. All actions SHALL respect existing budgets, authority, privacy and delivery rules.

#### Scenario: Complementary answer

- **WHEN** a peer sends a question to the named role and receives the requested kind back from that recipient on the issued receipt
- **THEN** both participants see the directed outcome and the turn admits no further question or reply

#### Scenario: A different kind or destination

- **WHEN** an answer changes kind or destination
- **THEN** the original stays open, an authorized clarification repeats the exact question at most once and a later mismatch cannot renew the allowance
- **AND** a third recipient gets only the answer deliberately directed there with its attribution

#### Scenario: Absent or changed authority

- **WHEN** the offer, participant, role, visibility, contact, mail authority or exact receipt is absent or superseded
- **THEN** no unauthorized delivery or repair occurs and the action confers no new authority

#### Scenario: Ordinary limits and private history

- **WHEN** the turn runs out of rounds or is replayed
- **THEN** no new request is scheduled for the exchange, private evidence stays with its admitted participants and a missing answer remains unresolved
