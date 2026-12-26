# Spec Delta

## ADDED Requirements

### Requirement: Composed identity ownership

Kuru SHALL check all retained and new identities before activating a composition. Existing parts MUST retain their member's private storage and membership. Independent parts and relationships across members MUST use the composition's own storage. A dream MUST keep changes on one candidate and promote or compensate affected membership together. Each contribution MUST preserve required roles.

#### Scenario: Existing and independent memories
- **WHEN** a part takes notes under the declared storage choice and its standalone mode runs later
- **THEN** an existing part finds its own notes, an independent part leaves the standalone store unchanged and unrelated histories remain separate.

#### Scenario: Archived or newly formed identity collides
- **WHEN** the resolved membership would use one ID for more than one part
- **THEN** admission fails without merging histories or publishing partial membership.
