## ADDED Requirements

### Requirement: Ask one question within an acting part's turn

Kuru SHALL expose `ask_user` as a native tool under the mode's ordinary eligibility, permissions, hooks, result projection, settlement, accounting and cancellation rules. Its only possible respondent SHALL be the local foreground person. A response MUST NOT grant permission or supply any other pending request.

#### Scenario: Permission and identity

- **WHEN** a part eligible for tools proposes a question
- **THEN** the default is allow and an ask rule requires only the question itself
- **AND** a matching deny hides and blocks it even under a competing allow or ask
- **AND** malformed input and rejected or invalid rewritten calls cannot reach a person

#### Scenario: Await a person

- **WHEN** a permitted question reaches its respondent
- **THEN** the call can wait without an elapsed-time cutoff and returns the accepted answer or explicit dismissal on the same call to the same actor
- **AND** only the question and intended identity are displayed, with no attached private history

#### Scenario: Nobody to ask

- **WHEN** a caller has no foreground human or its respondent is lost
- **THEN** the call settles as unavailable or cancelled without substituting a default, a model reply, a permission decision or an answer from another client
