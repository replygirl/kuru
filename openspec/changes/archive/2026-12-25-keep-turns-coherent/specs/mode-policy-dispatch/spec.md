## MODIFIED Requirements

### Requirement: Recorded influences on the public voice
The runtime SHALL keep wordless contributions distinct from attributed text. Each configured public response SHALL retain the actual voice, effective drivers, declared way of speaking, applicable face and the separate expression and reported state when available. Neither reply inspection nor replay SHALL expose private drafts.

#### Scenario: Silent influence and a distinct public voice
- **WHEN** a wordless unit affects a speaker's activation
- **THEN** the event names the influence, kind and strength, without synthesizing a message in that unit's voice.

#### Scenario: Public exchange
- **WHEN** a checked pair speaks publicly
- **THEN** the listener sees separately attributed public responses and neither private draft is used as a public response.

#### Scenario: A second speaker who cannot answer
- **WHEN** the second speaker of an exchange has no place in the turn, or fails after the first has answered
- **THEN** a missing place stops the turn before either speaks, and a later failure keeps the first answer with a label that names who did not reply.
