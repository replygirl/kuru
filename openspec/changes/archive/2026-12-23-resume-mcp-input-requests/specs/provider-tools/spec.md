## MODIFIED Requirements

### Requirement: Answer MCP questions on the originating tool call

For handshake revisions Kuru SHALL support bounded MCP elicitation on the originating tool call, in form mode from 2025-06-18 and URL mode from 2025-11-25. The client MUST validate answers, MUST NOT infer them from server defaults or model output, and SHALL cancel without waiting when no human is available. Sampling and unrelated or unsupported requests MUST remain refused.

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

## ADDED Requirements

### Requirement: Resume stateless MCP calls after private input

The client SHALL offer form and link elicitation on eligible foreground tool, prompt and resource requests. It MAY resume an input-required result only on the admitted operation after all requested inputs are confirmed. Each continuation MUST have a fresh ID and preserve original parameters and any current opaque state exactly. Answers and state MUST stay out of actor context, logs and history.

#### Scenario: Request another response

- **WHEN** a stateless tool returns a form followed by another question
- **THEN** each accepted answer goes to that alias over the same transport with the exact request and matching state. An omitted state is absent from that continuation, as are any earlier answers.

#### Scenario: Stop a question without retrying

- **WHEN** any question is dismissed or declined, input is unsupported or exceeds the call budget, or foreground ownership is missing or lost
- **THEN** no answer or repeated operation is sent and other work cannot inherit its state.
- **AND** the unfinished call is reported as unconfirmed input, not as an unknown outcome, and the server stays available.

#### Scenario: An answer has an uncertain result

- **WHEN** a response breaks after the client sends an accepted answer
- **THEN** Kuru does not resend it and preserves the unknown outcome.
