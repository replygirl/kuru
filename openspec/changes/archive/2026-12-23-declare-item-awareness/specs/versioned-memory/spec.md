# Spec Delta

## ADDED Requirements

### Requirement: Origin stays with the addressed project note

The project database SHALL retain an optional, checked item origin alongside the addressed note on its selected view. A typed note write and its origin MUST commit together under the existing receipt checks. The project upgrade SHALL preserve earlier untyped notes and historical reads, and older writers MUST refuse the newer schema.

#### Scenario: Identity through change

- **WHEN** the owner revises a note, the person corrects it or the profile moves the owner's layout
- **THEN** the same project, mode, owner and sequence retain the same origin while another unit cannot read the note.

#### Scenario: Explicit forgetting

- **WHEN** the person forgets a typed note
- **THEN** the live note and origin disappear together and an unrelated new note cannot inherit either one.
- **AND** prior checked revisions remain historical.

#### Scenario: Earlier schema and service boundary

- **WHEN** a project with old rows upgrades or a typed note travels through the local service
- **THEN** existing content and sequence survive, new typed rows retain their origin, and incompatible service peers refuse admission.
