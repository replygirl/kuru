## ADDED Requirements

### Requirement: Fit the prepared Chat Completions request

The connector SHALL build and measure the same bounded Chat Completions payload for actor work and compaction. It SHALL preserve instruction, history, model, effort and tool boundaries, and keep the caller's answer constraint separate from tool strictness. The request MUST reject unsupported images and incompatible typed blocks before dispatch.

#### Scenario: Compose a request for a local model
- **WHEN** an actor works with a selected model, available tools and a labelled context assumption
- **THEN** request sizing includes framing, instructions, role-labelled messages, any paired continuation, schema, functions and configured effort
- **AND** a strict function definition is sent only with explicit server support and an eligible schema

#### Scenario: Read previous history
- **WHEN** historical assistant records and tool results come from an earlier turn or another protocol
- **THEN** assistant messages keep their role and prior results are explicitly labelled historical tool data
- **AND** tool data cannot become instructions, a user directive or proof of a pending call

### Requirement: Settle Chat Completions streams

A Chat Completions connector SHALL project one bounded stream into Kuru's normalized observations. Only an unambiguous successful terminal response with complete calls MAY authorize a durable answer or tool dispatch. Status failures MUST use the existing private diagnostic and retry policy. Silence, cancellation and bounded resource use govern progress.

#### Scenario: Observe a complete stream
- **WHEN** a service fragments text and indexed function arguments across events and reports optional usage at completion
- **THEN** text and call fragments preserve order, final calls use distinct identifiers with valid JSON arguments and reported counts retain absent versus zero values
- **AND** each complete call still requires Kuru's permission, argument and dispatch checks

#### Scenario: Reject incomplete or unsafe responses
- **WHEN** a response truncates, contradicts a prior fragment, repeats an ID, exceeds a limit or fails to finish
- **THEN** Kuru commits no partial answer or call and reports a bounded diagnostic without server-supplied error text

#### Scenario: Bound HTTP attempts
- **WHEN** a connection rejects a request, stalls or returns a transient status
- **THEN** retryable failures use one operation budget and authenticated endpoint, with each actual attempt recorded
- **AND** a progressing stream can cross multiple silence windows while a stalled stream terminates without replay

### Requirement: Keep Chat Completions reasoning within a live tool exchange

Raw reasoning returned beside a Chat Completions answer MUST remain connector-private to the producing actor's live tool exchange at the same recipient and model. It MUST NOT enter messages, logs, summaries, events, persistent history or exchanges with other actors or providers.

#### Scenario: Continue a tool exchange
- **WHEN** a service requires the reasoning associated with a completed tool request
- **THEN** the next matching request returns that service's thinking under the original field, followed by the validated tool results in call order
- **AND** absent, duplicate or unrelated results cannot unlock a private continuation

#### Scenario: Change recipient or lose pending state
- **WHEN** the owner, session, turn, model or credential changes, or required live material is gone
- **THEN** the earlier reasoning cannot be sent or reconstructed from stored data
- **AND** a server that requires unavailable reasoning can reject the exchange without an automatic retry through another route
