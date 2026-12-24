## ADDED Requirements

### Requirement: Served public turns

An authorized `ask_pool` request SHALL use one ordinary controlled turn with an optional part as explicit target. Trust, session ownership, journal, hooks, limits and independent nested permissions MUST apply. Only the final public answer, speaker identity, session and turn IDs, response outcome, limit status, usage and any explicit output truncation status may be returned. Errors MUST omit private detail.

#### Scenario: Continuation across clients

- **WHEN** a client asks a question and a later authorized call supplies its resulting session ID
- **THEN** the second call continues that session in the reviewed workspace, a call without an ID starts a separate one and an already driven session cannot be taken over

#### Scenario: No authority to act

- **WHEN** a client lacks a matching permission or tries to supply an approval in its arguments
- **THEN** no session or turn is opened and the client cannot promote its own action

#### Scenario: Cancellation after admission

- **WHEN** the client cancels a turn or disconnects while it is active
- **THEN** the runtime settles the admitted work, retains its journal outcome and releases the session driver before the server exits or accepts replacement work
