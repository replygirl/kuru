## ADDED Requirements

### Requirement: Respond to one local part question

The terminal SHALL identify the asking part, present the public question and disclose where a response will appear. The person MUST be able to type an answer, dismiss or interrupt. Answer input SHALL remain separate from permission approval, MCP forms, queued drafts and slash commands.

#### Scenario: Deliberate response

- **WHEN** an acting part asks while the terminal is attached
- **THEN** the person can review the full question before explicitly submitting a nonempty checked answer
- **AND** pasted text, a resize or a stale input event cannot automatically submit a response

#### Scenario: Dismiss or interrupt

- **WHEN** the person dismisses the question
- **THEN** the part receives dismissal and the current turn may continue
- **WHEN** the turn is interrupted with a question pending
- **THEN** the prompt closes without inventing an answer or leaving a waiter for the next turn
