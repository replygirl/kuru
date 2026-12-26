## ADDED Requirements

### Requirement: Unconfirmed API recipient in an unattended run

A headless conversation MUST refuse an unknown recipient of existing project data without prompting or granting authority. It MUST preserve subscription refusal semantics and report an API refusal on standard error with status 3, a fixed error name and the next step. No key, endpoint, account identifier or prompt may appear in the refusal.

#### Scenario: New, repeated and changed selection
- **WHEN** the first direct API invocation starts in a verified empty project and a later invocation chooses the same destination
- **THEN** the later invocation can run unattended.
- **WHEN** a new or resumed session selects an unrecognized API recipient in that project
- **THEN** the recipient gets no request and the caller receives `provider_destination_unconfirmed` on standard error with no standard output.
