# Messaging service

## ADDED Requirements

### Requirement: Independent channel operation

The receiver SHALL operate each configured adapter independently under the selected local user and route Discord messages through the same access, session, reply and one-use permission checks as Telegram. A piped credential SHALL select only the named account. Separate statuses SHALL describe each adapter without exposing platform payloads or secrets.

#### Scenario: Credentials unavailable

- **WHEN** one account is absent, rejected or temporarily offline
- **THEN** the other configured adapter continues accepting authorized turns
- **AND** local status identifies the affected adapter, its state and a bounded reason.

#### Scenario: Single piped account

- **WHEN** a person supplies one credential on standard input
- **THEN** only that named adapter is contacted and no native credential is read or changed.

#### Scenario: Verified Discord delivery

- **WHEN** a paired sender uses a verified direct room or explicitly addresses the bot in an enabled channel
- **THEN** the service delivers the disclosure before storing that sender's first turn and returns only public content to the originating room
- **AND** an unknown, unaddressed or disabled sender starts no turn and receives at most a pairing code.

#### Scenario: Review and replay

- **WHEN** Discord delivers a message again after a reply or disconnect
- **THEN** Kuru can return an exact completed answer with the original source without repeating the turn or its effects
- **AND** an uncertain turn stays blocked while only a fresh exact response from a still-authorized direct approver can settle a pending question.

#### Scenario: Stop

- **WHEN** the person interrupts the service during an exchange or review
- **THEN** all selected connections unwind and settle work under the same retained receiver lock
- **AND** stopped processes leave no live status or new approval grant.
