## ADDED Requirements

### Requirement: Review a repository contribution to provider assignments

Kuru MUST bind the affected participant selections and the provider connections they use to exact-root review when a repository contributes to either. A grant SHALL cover the specific configuration and target references, with redacted presentation. Reviewing a repository MUST NOT count as confirmation of a project recipient.

#### Scenario: Changing the selected service
- **WHEN** an automatic source assigns an actor or contributes a field to its connection
- **THEN** unapproved inference sends no request and the manifest identifies the routing authority
- **AND** editing the assignment, destination or a pool member invalidates the approval

#### Scenario: A command with no assigned actor
- **WHEN** a command only inspects the main connection or performs a fixed account operation
- **THEN** an unrelated assigned connection contributes no credential lookup or endpoint contact
