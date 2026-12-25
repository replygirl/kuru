## ADDED Requirements

### Requirement: Recorded influences on the public voice
The runtime SHALL keep wordless contributions distinct from attributed text. Each configured public response SHALL retain the actual voice, effective drivers, declared way of speaking, applicable face and the separate expression and reported state when available. Neither reply inspection nor replay SHALL expose private drafts.

#### Scenario: Silent influence and a distinct public voice
- **WHEN** a wordless unit affects a speaker's activation
- **THEN** the event names the influence, kind and strength, without synthesizing a message in that unit's voice.

#### Scenario: Public exchange
- **WHEN** a checked pair speaks publicly
- **THEN** the listener sees separately attributed public responses and neither private draft is used as a public response.

### Requirement: Isolated observation
The observer SHALL receive only the process or public content permitted by the declaration. An observation SHALL NOT route work, publish a message to an actor, influence selection or execute a tool.

#### Scenario: Process-only request
- **WHEN** observation of a settled turn is requested in a process-only mode
- **THEN** the observer sees only process facts, the request offers no tools and an invented tool call has no effect.
