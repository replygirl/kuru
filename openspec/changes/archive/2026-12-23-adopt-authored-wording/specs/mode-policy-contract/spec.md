# Spec Delta

## ADDED Requirements

### Requirement: Adopt authored wording by identity at launch

Kuru SHALL compare stored membership to the selected definition without mutation and adopt changed authored instructions in one checked revision on launch. Adoption MUST preserve stable IDs, memories, live edits, standing, dream additions and earlier history. An admitted session SHALL use its own definition for provider requests despite later adoptions. Dream undo SHALL preserve the adopted wording.

#### Scenario: Earlier pool

- **WHEN** stored parts carry different instructions for the same stable IDs
- **THEN** inspection identifies the differences without writing
- **AND** launch records one conditional membership update under the active generation, with no adoption write on a repeat launch
- **AND** an unchanged resumed session contributes no duplicate checkpoint, while new sessions and changed projections still persist

#### Scenario: Roster changes

- **WHEN** an authored part was renamed or retired and a dream added a replacement
- **THEN** adoption updates only the matching original's instruction, keeps its name and standing and preserves the added part's exact bytes
- **AND** undo restores the previous roster with the adopted instructions

#### Scenario: Two generations

- **WHEN** an earlier session continues after another launch adopted a different instruction
- **THEN** requests from both parts and relationships keep each session's admitted wording and writes retain its generation
- **AND** an older reload cannot undo a later adoption

#### Scenario: Racing change

- **WHEN** membership changed since the checked comparison
- **THEN** no stale roster can be installed
- **AND** launch accepts an already completed adoption or reports the conflict without blindly retrying it
