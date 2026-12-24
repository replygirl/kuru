# Spec Delta

## ADDED Requirements

### Requirement: Human inspection of held notes

The existing human note reader SHALL preserve private note wording and stable sequence regardless of the item's current standing or influence. It SHALL distinguish marked items by origin and kind without requiring a model request. The terminal MUST keep edit and forget controls usable.

#### Scenario: Barred or weak note

- **WHEN** the person inspects a marked note excluded from an actor's prompt
- **THEN** the identity, sequence, kind and original wording remain available in the existing bounded view.

#### Scenario: A plain earlier note

- **WHEN** the person opens a note with no declared item
- **THEN** no inferred origin or awareness rule changes its text, markers or identity.
