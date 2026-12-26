# Spec Delta

## ADDED Requirements

### Requirement: Admit scheduled turns under existing authority

Kuru MUST keep an unattended check-in bound to the selected sender and session. Explicit denial MUST override the delivery grant. A scheduled turn MUST follow ordinary mode, visibility, tool, safety and public projection rules without accepting a reviewer or an attachment.

#### Scenario: Refusal precedes unapproved work

- **GIVEN** the checked opt-in and a matching deny rule
- **WHEN** a driver receives the scheduled purpose
- **THEN** the driver refuses before fresh turn work or a send
- **AND** no config rule grants the authority to opt in

#### Scenario: An unattended check-in needs an approval

- **WHEN** a scheduled turn requests an effect that needs an unanswered approval
- **THEN** the effect stays blocked, including on an attached interactive terminal
- **AND** the sender cannot answer that request

#### Scenario: Peers respond under the selected mode

- **WHEN** an admitted purpose reaches the ordinary turn engine
- **THEN** the selected mode governs speaker selection and safety as on an ordinary channel
- **AND** only the bounded public reply crosses the adapter boundary

### Requirement: Distinguish scheduled contact durably

Kuru MUST identify scheduled origin on public records, exact retry and history displays independently of wording, without reinterpreting earlier messages or leaking delivery identifiers.

#### Scenario: Same external identifier

- **WHEN** ordinary and scheduled traffic have the same channel identifiers
- **THEN** their turn IDs differ
- **AND** a missing or changed source cannot replay a completed check-in journal under an earlier format

#### Scenario: History is reopened

- **WHEN** a person views or exports a session containing scheduled and ordinary turns
- **THEN** the scheduled turn retains its origin alongside the original purpose
- **AND** legacy records retain their original meaning
