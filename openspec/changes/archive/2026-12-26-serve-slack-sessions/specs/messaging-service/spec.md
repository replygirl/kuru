# Spec Delta

## ADDED Requirements

### Requirement: Authenticated Slack delivery

The receiver SHALL use an authenticated outbound Socket Mode connection for Slack. It MUST admit an event only for the connected app and the bot's verified workspace and identity. The same pairing, disclosure, one-use review, session and public reply rules apply to this connection.

#### Scenario: Different installation

- **WHEN** an envelope is for another app, team or installation, or lacks proof of the bot authorization
- **THEN** it supplies no message to the runtime, starts no turn and receives no reply.

#### Scenario: Receiving traffic under load

- **WHEN** the socket carries envelopes while a turn runs
- **THEN** acknowledge ignored envelopes and messages accepted into a bounded queue while continuing to answer keepalive frames
- **AND** on overflow leave the unaccepted envelope unacknowledged, surface the connection failure and reconnect.

#### Scenario: Authorized sender in a thread

- **WHEN** a paired human sends a direct message or explicitly addresses the bot in a locally enabled Slack conversation
- **THEN** disclose the audience before the first turn and send only the public answer back to the same room and thread
- **AND** ignore unrelated traffic and return at most a pairing code to unknown humans.

#### Scenario: Repeated event

- **WHEN** Slack wraps the same event in a new envelope after the receiver restarts
- **THEN** use the event identity to reconcile the exact completed turn without duplicating a tool effect
- **AND** report uncertainty when delivery cannot be verified.

### Requirement: Slack media destinations

The transport MUST keep app, bot, private file and upload credentials on their own approved requests. Kuru SHALL reject an invalid installation or transfer destination before sending bytes to it.

#### Scenario: Checked transfer

- **WHEN** a permitted sender attaches a supported file or the receiver supplies an authorized audio reply
- **THEN** limit downloads to the verified workspace on Slack's file host, enforce size and completeness, and upload using only the supplied upload ticket
- **AND** confirm the returned file identity for the intended destination before claiming success.

#### Scenario: Untrusted transfer instruction

- **WHEN** an endpoint redirects, points to a different host or supplies an invalid path
- **THEN** send no credential or attachment to that destination and expose no secret in errors.
