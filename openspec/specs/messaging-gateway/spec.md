# messaging-gateway Specification

## Purpose
Bind verified messaging accounts to locally approved workspaces and conversations. Keep each delivery on its original route, require a successful first disclosure and check reply destinations before acknowledging a send.

## Requirements

### Requirement: Authenticated platform event contract

The gateway SHALL map Telegram, Discord and Slack messages using only the installation identity and platform-supplied delivery coordinates. It SHALL keep secrets outside the payload contract, ignore bot events and unrelated group traffic, and produce bounded plain replies addressed only to the verified conversation.

#### Scenario: Same message in three platform shapes

- **WHEN** an adapter receives a direct message or an explicitly addressed group message from a human
- **THEN** its normalized address, time and delivery ID are independent of embedded user text
- **AND** an unsupported attachment is distinct from ordinary text and never fetched during decoding.

#### Scenario: Reply routing

- **WHEN** a reply exceeds the platform's text ceiling or resembles markup
- **THEN** split it at whole characters without widening the audience, expanding mentions or following links
- **AND** refuse a reply for another installation or an incompatible conversation.

### Requirement: Authorization before selecting a session

The gateway SHALL use the connected installation, platform-authenticated account and conversation to decide whether a message can reach Kuru. An unpaired account can receive only a short-lived single-use pairing code. Only a local choice can associate that account with a workspace and separately grant ownership or approval authority.

#### Scenario: Unknown account in a direct conversation

- **WHEN** the same unknown sender contacts an installation repeatedly
- **THEN** the policy can issue a bounded invitation and cannot select a project or session
- **AND** an expired, used or unrelated code cannot authorize anyone.

#### Scenario: Disabled group or unrelated chatter

- **WHEN** a group is disabled or a group message does not address the bot
- **THEN** it creates no invitation, notice, binding or dispatch
- **AND** enabling a named group still leaves every unknown member unpaired.

#### Scenario: Pending traffic at grant time

- **WHEN** the sender has just been paired, the group enabled or the binding redirected by a local user
- **THEN** never dispatch the message that requested pairing or an event no newer than the applicable grants
- **AND** invite a paired sender to resend when the timestamps cannot prove the message arrived after the grant.

#### Scenario: Separate reviewer

- **WHEN** the person approves a pairing locally
- **THEN** own-account access and approval rights are independent choices
- **AND** only the designated approver in an authorized direct conversation for that project and installation may answer its requests.

### Requirement: Disclosed conversation binding

A paired account MUST have a distinct binding for each direct conversation, group and thread. A turn SHALL remain unavailable until delivery of its informational notice has been acknowledged. Only local confirmation against a displayed audience can point a binding at an existing session.

#### Scenario: First message and failed notice

- **WHEN** a paired account addresses an enabled room for the first time
- **THEN** disclose memory retention, platform visibility and the group's access before allowing a session
- **AND** a failed or stale notice confirmation cannot open a session.

#### Scenario: Session ownership and review

- **WHEN** two authorized accounts share an enabled room
- **THEN** each selects only its own workspace and conversation, separate from private messages
- **AND** a changed, revoked or already bound destination cannot be substituted during local confirmation.

#### Scenario: Persistence and revocation

- **WHEN** the gateway reloads checked records or the person revokes an account or group
- **THEN** valid surviving bindings retain their own session and disclosure status
- **AND** stale decisions, malformed records and references to removed authority cannot resume access.

#### Scenario: Many threads

- **WHEN** thread bindings fill the access record and a new conversation, pairing or session needs room
- **THEN** retire the oldest thread bindings of the account that has the most, so the change fits
- **AND** keep every direct and room binding, and refuse the change if no thread binding can make room.

#### Scenario: Redelivery after a move

- **WHEN** the platform sends an old delivery again after an account or conversation changes session
- **THEN** reject it before dispatch, even after restart
- **AND** an available exact redelivery for the same binding remains eligible for the session's journal check
- **AND** expiration or capacity pressure cannot make a discarded event eligible again.

### Requirement: Send one-shot messages without claiming the inbox

A one-shot sender SHALL authenticate the bot installation, preserve the existing destination and send-result checks and avoid claiming the interactive event stream. Inspection of held updates MUST leave them available to the receiver and MUST NOT disclose unrelated message contents or claim a complete queue unless the service supplies one.

#### Scenario: A one-shot sender authenticates

- **WHEN** Kuru begins a send-only launch
- **THEN** the adapter verifies the bot account with its normal credential and authentic API and uses no live event socket
- **AND** different installations cannot share a recipient

#### Scenario: Telegram holds replies

- **WHEN** an installation requests its held stop replies
- **THEN** the adapter checks the oldest unconfirmed updates without advancing the offset
- **AND** returns only addressed off requests with sender, destination and sent time for a fresh authorization check
- **AND** an unreadable or full page cannot silently authorize contact

#### Scenario: No replayable queue

- **WHEN** a Discord or Slack sender opens without the app's live event session
- **THEN** the adapter reports that pending replay is unavailable and never scans private channel history to replace that session
