# discord-transport Specification

## Purpose
Receive messages through resumable Discord bot sessions and deliver replies to the verified conversation while keeping bot credentials private.

## Requirements

### Requirement: Receive verified Discord messages

The gateway SHALL authenticate the selected bot over a secure connection, request only direct and guild message events and validate the destination of a private message before treating it as direct. It MUST keep heartbeats independent of turn processing, bound pending data and expose interruption or refusal without remote details.

#### Scenario: Busy caller

- **WHEN** the caller is still processing an earlier message
- **THEN** the connection acknowledges heartbeat requests and tracks the latest dispatch
- **AND** it retains only bounded incoming work.

#### Scenario: Session recovery

- **WHEN** a connection breaks and the session is resumable
- **THEN** resume through the checked Discord gateway with the retained session and sequence
- **AND** preserve message identity across replay without resending any reply.

#### Scenario: Unverified conversation

- **WHEN** a private event lacks one confirmed matching recipient or a group message does not address this bot
- **THEN** it cannot start a channel turn.

#### Scenario: Invalid identity or endpoint

- **WHEN** a connection attempt receives a refused credential, malformed response or unauthorized destination
- **THEN** stop with a fixed issue and keep credentials, request URLs and upstream bodies out of the error.

### Requirement: Bounded Discord delivery

The Discord transport SHALL send only to the specified installation and channel. It MUST leave automatic retransmission off and return checked delivery evidence. Media downloads require a separate caller request, an allowed CDN location and a bound on bytes received.

#### Scenario: Reply outcome

- **WHEN** a caller sends an authorized text part or audio file
- **THEN** suppress mentions and accept only a matching message acknowledgement
- **AND** distinguish an explicit rate limit from rejection and an uncertain post.

#### Scenario: Attachment confinement

- **WHEN** a caller requests media for an incoming event
- **THEN** keep bot authorization off CDN requests
- **AND** refuse mismatched installations, redirects, partial transfers and excess data.
