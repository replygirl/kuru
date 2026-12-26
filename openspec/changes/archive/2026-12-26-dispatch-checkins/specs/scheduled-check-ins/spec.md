## ADDED Requirements

### Requirement: A due turn uses one authorized receiver and driver

An active gateway SHALL service due plans for its authenticated platform through that connection alone. It MUST use the exact named workspace, sender, session and purpose, apply the current deny and configuration gates, and submit a scheduled, text-only turn without a reviewer. A handoff failure MUST NOT permit a new driver as a fallback.

#### Scenario: The active session is attached elsewhere

- **WHEN** a reserved check-in is handed to the current session owner
- **THEN** it rechecks the receiver, reservation, purpose and target under local authority before admitting the exact scheduled turn, and rejects changes, replays, images or any request for a reviewer

#### Scenario: An authorization or project changed

- **WHEN** the workspace requires review, delivery is denied, or the sender was removed after enrollment
- **THEN** no check-in is sent and a private record explains what blocked it

### Requirement: Check-in publication is a single external effect

The dispatch owner SHALL publish only one complete public text response and only after a durable charge. It MUST suppress attempts withdrawn before dispatch, and it MUST never retry an uncertain external send.

#### Scenario: The person stops contact during preparation

- **WHEN** the person withdraws a pending plan while its response is being generated
- **THEN** a subsequent charge refuses contact and the private history shows no successful delivery

#### Scenario: The reply is unsafe to publish

- **WHEN** the turn reports missing approval or denied tools, is incomplete, contains no public answer or would require more than one message
- **THEN** the recipient receives neither a diagnostic nor a partial message

#### Scenario: The send result is lost

- **WHEN** the charged sender cannot establish platform acceptance
- **THEN** history records uncertainty, the attempt counts against the limit and no restart retries that send
