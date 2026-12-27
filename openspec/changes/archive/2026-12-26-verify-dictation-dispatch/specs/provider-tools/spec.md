## MODIFIED Requirements

### Requirement: Explicit transcription under one approved ChatGPT session

Only the active ChatGPT session SHALL submit an explicitly supplied bounded recording to the fixed transcription service. The operation MUST verify the session selected for this clip before every send, including retries and MUST NOT send prompts, conversation, local paths or credentials for another route.

#### Scenario: A valid clip on the selected session
- **WHEN** the session accepts a clip and the service returns a usable transcript
- **THEN** the connector SHALL send one WAV file in the transcription request and return bounded plain text without storing the recording or contacting a conversation endpoint

#### Scenario: Missing sign-in or replaced destination
- **WHEN** the session is unavailable, the login has changed since selection or the recording is empty, silent or too large
- **THEN** the connector SHALL reject transcription without sending any audio

#### Scenario: Unavailable service or unusable response
- **WHEN** the service refuses a request, stalls, redirects or supplies an oversized or invalid response
- **THEN** the connector SHALL return an actionable fixed error after applicable bounded recovery without exposing provider data or moving the recording to another route

#### Scenario: Login replaced after refusal
- **WHEN** a temporary response permits retry and the selected sign-in has since changed
- **THEN** the connector SHALL fail without sending the recording again

#### Scenario: Slow upload
- **WHEN** the transport consumes successive pieces of a recording
- **THEN** the connector SHALL renew the wait for response headers on that progress
- **AND** it SHALL bound silence during upload and after the final piece

#### Scenario: Hosted draft with paragraph boundaries
- **WHEN** an otherwise valid transcript contains carriage returns, newlines or tabs
- **THEN** the connector SHALL convert those separators to spaces for editing and continue to reject unsafe control characters
