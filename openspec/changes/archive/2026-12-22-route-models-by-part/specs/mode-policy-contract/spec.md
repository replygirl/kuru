# Spec Delta

## ADDED Requirements

### Requirement: Independent Codex choices have no execution authority

A profile MAY declare a model and effort per identity for the Codex subscription route. The runtime SHALL resolve a person's specific choice first, then a mode declaration, then any applicable deliberation tier, then the project selection. The four built-ins SHALL initially declare none. Another actor's selection, provider output or an API-key route MUST NOT supply a Codex override.

#### Scenario: Ordered explicit selections
- **WHEN** a part has both a mode declaration and a personal choice
- **THEN** its requests follow the personal choice. Clearing that choice reveals the declaration and removing both exposes the remaining defaults.

#### Scenario: Membership and route isolation
- **WHEN** a person switches modes, a dream adds a part, a relationship speaks or the provider changes
- **THEN** requests use only the applicable choice for the current identity and route. A relationship never inherits a member's selection.
