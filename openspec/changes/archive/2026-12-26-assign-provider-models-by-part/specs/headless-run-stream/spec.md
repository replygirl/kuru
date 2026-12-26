## ADDED Requirements

### Requirement: Refuse an unknown assigned recipient without an approval channel

A headless invocation MUST NOT confirm an assigned service on its own. The CLI SHALL report a structured destination refusal with status 3 before the unapproved recipient receives a request. A previous local decision for the exact project and recipient MAY be reused. A project with no history grants no right to assign additional recipients automatically.

#### Scenario: Unconfirmed assigned actor
- **WHEN** a headless turn first reaches a part assigned to an unrecognized service
- **THEN** the service sees no traffic, the process returns a structured refusal and a later unattended run cannot inherit a grant from the refusal
- **AND** after a local confirmation, the same assigned recipient can be used on resume or in another session
