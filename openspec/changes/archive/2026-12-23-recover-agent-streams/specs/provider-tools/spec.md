## ADDED Requirements

### Requirement: Checked outbound A2A task streams

A permitted A2A call SHALL use streaming when negotiated and preserve direct text interoperability otherwise. Kuru MUST consume only a confirmed answer or explicit task outcome. Recovery and cancellation MUST stay on the reviewed alias, credentials, caller context and verified task. A transport loss MUST NOT trigger another send. Missing or contradictory evidence MUST preserve uncertainty.

#### Scenario: A streaming peer responds

- **WHEN** a negotiated peer sends fragmented JSON-RPC events
- **THEN** the caller gets one bounded authoritative answer with supported text and explicit non-text omissions. No provisional text or reflected credential enters a receipt.

#### Scenario: An acknowledged stream ends early

- **WHEN** a stream drops after naming an active task
- **THEN** the connector can resubscribe and read that task within a finite recovery path. It never repeats the original SendStreamingMessage or follows a peer-provided address.

#### Scenario: A first acknowledgement is missing

- **WHEN** no task address arrived before a stream was lost
- **THEN** Kuru can list only the caller's context and requires one unambiguous match for the exact originating message. An incomplete, foreign, missing or conflicting result cannot grant authority.

#### Scenario: A turn is cancelled

- **WHEN** a running turn is cancelled after proving an active remote task
- **THEN** the connector stops the stream and awaits one scoped cancellation attempt. Unconfirmed outcomes, changed workspace and unknown tasks cannot be treated as delivery failures safe to retry.

#### Scenario: Authenticated native federation

- **WHEN** a configured Kuru part sends to a streaming Kuru peer
- **THEN** the peer receives one explicit text message with an approved bearer. Missing or wrong credentials yield no remote turn and no credential appears in local records.
