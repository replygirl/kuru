## ADDED Requirements

### Requirement: Authorized A2A exchange by each acting part

The runtime SHALL offer configured A2A aliases to every admitted part with workspace tool access during deliberation, work for peers and speaking. Each explicit send MUST use the acting part's opaque context, alias permission and shared allowance. Its receipt MUST remain private to that actor. Only contributions and messages permitted by the mode may carry information onward.

#### Scenario: Work before speaking

- **WHEN** two acting parts address the same alias in a turn
- **THEN** only their explicit messages reach the agent, with separate opaque contexts, individually attributed private records and debits against the same allowance.

#### Scenario: Restricted execution

- **WHEN** the mode withholds workspace tools, the alias is denied or the allowance is spent
- **THEN** a proposed send cannot fetch a card or transmit a message.

#### Scenario: A peer contributes an answer

- **WHEN** an acting part receives a private agent result and submits an explicit contribution to a speaker
- **THEN** visibility and contribution rules govern the contribution and no other part receives the original receipt or unrelated private history.
