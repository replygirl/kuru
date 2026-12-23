# Spec Delta

## ADDED Requirements

### Requirement: Durable session workspace identity

Creation and fork in a checked workspace MUST include that workspace's origin in the same catalog transaction as the new session. The origin SHALL be immutable across later mutations and participate in exact driver selection. A stored path MUST NOT supply filesystem, configuration or permission authority. Catalogs and historical exports MUST preserve older records without assigning a guessed identity.

#### Scenario: Fork at the caller's checkout
- **WHEN** a session started in one checkout is forked into another checked workspace of the same project
- **THEN** the child records the destination origin and its public fork boundary, while the source retains its own origin and generation.

#### Scenario: Reject a mismatched workspace
- **WHEN** creation is requested with a changed directory or a workspace belonging to a different project
- **THEN** creation fails before any new catalog record or revision becomes visible.

#### Scenario: Upgrade a catalog with earlier sessions
- **WHEN** the owner upgrades a project with existing sessions
- **THEN** their catalog, public history and older revisions remain readable with absent workspace metadata and a record requiring an origin cannot silently lose it.
