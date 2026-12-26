# Spec Delta

## MODIFIED Requirements

### Requirement: Share only individually selected visible notes

The person MAY select ordinary project notes, including a visible dream episode's wording, by retained part or relationship and sequence for a session document. The exporter SHALL check the selected session's mode and each note at the same committed revision. Human inspection of private records SHALL retain its existing behavior.

#### Scenario: A relationship and a part

- **WHEN** a person includes one available part note and one available relationship note
- **THEN** each is identified as written by that part or relationship, separate from what the person said
- **AND** neighboring or unselected notes and edit history remain private

#### Scenario: The source is withheld

- **WHEN** a selected note is absent, withheld, specific to a mode's private records, outside the project or currently covered by a substituting digest
- **THEN** Kuru refuses the selection without revealing the excluded content or publishing a partial file
- **AND** an ordinary note remains eligible under a policy that keeps originals available

#### Scenario: The selected note is a dream episode

- **WHEN** the person selects one visible episode in that project
- **THEN** preview and export include only its wording and ordinary author attribution
- **AND** session, turn and dream references from its private history remain excluded

#### Scenario: The selected record is a digest

- **WHEN** the person selects a digest itself
- **THEN** the selection is unavailable, even if the mode permits selecting its originals
