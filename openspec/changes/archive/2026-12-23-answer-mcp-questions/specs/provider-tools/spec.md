## ADDED Requirements

### Requirement: Answer MCP questions on the originating tool call

Kuru SHALL support bounded MCP elicitation on the originating tool call, in form mode from 2025-06-18 and URL mode from 2025-11-25. The client MUST validate answers, MUST NOT infer them from server defaults or model output, and SHALL cancel without waiting when no human is available. Sampling and unrelated or unsupported requests MUST remain refused.

#### Scenario: Answer the right server

- **WHEN** an active stdio or Streamable HTTP tool requests a valid form or link
- **THEN** the original request ID receives the person's accept, decline or cancel action, with typed content only for an accepted form, and no answer is sent on another call.

#### Scenario: No eligible respondent

- **WHEN** a headless or relay turn receives a supported request or the foreground respondent disappears
- **THEN** Kuru returns cancellation without opening a browser, consulting a model or waiting for anyone else.

#### Scenario: Preserve transport ownership

- **WHEN** human review takes longer than the normal inactivity interval
- **THEN** Kuru excludes human waiting from inactivity, keeps cancellation effective, limits repeated questions and resumes ordinary progress checks on reply.

#### Scenario: Invalid or unsupported question

- **WHEN** a server sends malformed fields, an unsafe URL, an elicitation outside a call or a request incompatible with the negotiated version
- **THEN** Kuru withholds private input and launches no external process.
