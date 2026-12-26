## ADDED Requirements

### Requirement: Review and display provider changes

The local foreground terminal SHALL require the same project destination decision for a provider reached by fallback as for direct selection. The conversation MUST show one notice per move, naming the actor, rejected and replacement entries and rejection category. The notice MUST NOT become actor input.

#### Scenario: The person declines
- **WHEN** a chain reaches a new destination and the person declines, cancels or loses the review
- **THEN** the service receives no request and this chain stops without bypassing it

#### Scenario: The person accepts
- **WHEN** the person confirms that destination and retained memory has the same project identity
- **THEN** the next admitted move may proceed after one visible notice
- **AND** subsequent use in a resumed or new session reuses the same confirmation without a new prompt
