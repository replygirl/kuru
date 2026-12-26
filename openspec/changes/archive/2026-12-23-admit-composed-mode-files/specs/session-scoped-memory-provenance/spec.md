# Spec Delta

## ADDED Requirements

### Requirement: Composed writer provenance

For a part writing in a composed session the recorded provenance SHALL identify the composition and the contributing member alongside the actual identity and generation. Cross-member work MUST be attributed to the correct common owner without assigning privileges to any contributing part.

#### Scenario: Inspect a composed note
- **WHEN** a person inspects a revision containing a part's note
- **THEN** the attribution names the composition and member even when the note is kept under the member's existing namespace.
