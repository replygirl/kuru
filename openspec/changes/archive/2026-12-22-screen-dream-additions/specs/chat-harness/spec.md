# Spec Delta

## ADDED Requirements

### Requirement: Transcript roles survive display name collisions

The terminal SHALL use the origin of a message to distinguish a peer reply, the person's message and a runtime notice through live display, relabeling and page installation. A peer name MUST NOT select the person's label or notice behavior.

#### Scenario: Historic part named user
- **WHEN** a saved reply belongs to an existing part named `user`
- **THEN** the transcript preserves its peer presentation and only the person's message is shown as `you`.
