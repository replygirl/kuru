## ADDED Requirements

### Requirement: Independent A2A conversations

The listener SHALL select one checked project session per inbound conversation, return its context identifier and generate a fresh context when none is supplied. It MUST authenticate and validate text input and supported methods before selecting or creating a session. Exact part targets MUST retain ordinary public turn and mode eligibility semantics.

#### Scenario: Explicit conversations and restart

- **WHEN** two conversations send different questions with the same message identifier and the listener restarts
- **THEN** the retained transcripts and replies stay distinct, and an exact retry returns only the original conversation's answer without new inference.

#### Scenario: Implicit conversation

- **WHEN** two calls omit the context identifier
- **THEN** each reply identifies a different conversation and a subsequent message may explicitly continue either one.

#### Scenario: Invalid content and unsupported operations

- **WHEN** a client submits file or data parts, requests push notifications or asks for an extended card
- **THEN** the service returns the A2A content-type, push-unsupported or missing-extended-card error before a session or provider effect.

#### Scenario: Busy or unproven binding

- **WHEN** another process drives the conversation or the catalog or session lacks the checked conversation binding
- **THEN** the listener refuses the turn without dispatching or returning stored material.

#### Scenario: Someone selects the new session first

- **WHEN** the new catalog row changes or runtime state appears between creation and driver selection
- **THEN** the listener refuses the original binding attempt and cannot adopt that state on a later request.

#### Scenario: Local continuation after remote work

- **WHEN** the most recent conversation was started by an A2A client
- **THEN** ordinary continuation selects the latest active local conversation, and explicit local resume of the bound session directs the user to fork a settled public prefix.
