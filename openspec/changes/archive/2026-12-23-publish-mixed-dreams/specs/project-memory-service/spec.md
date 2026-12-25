## ADDED Requirements

### Requirement: Checked decision across two store owners

The owners SHALL require authenticated, exact candidate and store identities for joint publication. One durable decision MUST govern both main revisions. Before a decision to publish, neither scope may expose changes. From that decision through proof of both effects, current and newly opened clients, including offline readers and maintenance, MUST NOT observe or modify a partially published result. Ordinary work SHALL NOT wait indefinitely for joint admission.

#### Scenario: Interrupted between stores

- **WHEN** publication stops after one store transitions
- **THEN** neither owner admits a partial ordinary read or mutation
- **AND** checked recovery uses the recorded decision and exact transition evidence to complete only outstanding work before releasing access.

#### Scenario: The caller loses the final response

- **WHEN** both transitions succeed and a response is lost
- **THEN** existing proof resolves the request without a duplicate transition or another consolidation.

#### Scenario: An owner or reader changes during preparation

- **WHEN** a conflicting client holds an offline view or an owner is replaced before its candidate can be verified
- **THEN** publication cannot admit a changed selection or expose a half result.

#### Scenario: A decision cannot be proved

- **WHEN** candidate, identity or outcome evidence is inconsistent or unavailable
- **THEN** the service refuses unsafe access and preserves evidence for recovery.
