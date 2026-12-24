## ADDED Requirements

### Requirement: Checked transfer ownership and single delivery

A project transfer SHALL have a bounded, session-local address and a marker free of wording. The service MUST couple a change of holder, release, delivery or forget to the exact current record in one checked operation. Earlier ordinary notes and classified origins SHALL retain their meaning.

#### Scenario: Concurrent or repeated transfer

- **WHEN** a slot is occupied or a stale holder tries to act
- **THEN** the operation is refused without losing or replacing the original
- **AND** an unknown write outcome must be reconciled before further mutation

#### Scenario: Release survives interruption

- **WHEN** a release commits and the service reply is lost
- **THEN** recovery converges on one durable effect and replay creates no second copy

#### Scenario: Forgotten contribution

- **WHEN** the person forgets a waiting message or carried item
- **THEN** no outstanding marker can later publish it or expose its wording
- **AND** a later use of the same slot is independent
