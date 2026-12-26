## ADDED Requirements

### Requirement: Deliberate local sharing of conversation passages

The person SHALL be able to preview and confirm an offline printable HTML selection for one session at a single committed main revision. The document SHALL present attributed prose, dates where known, selected notes and a plain account of scope, exclusions, omissions and truncation. No provider request, upload or memory write is permitted.

#### Scenario: Review a calendar range

- **WHEN** the person previews a session for an inclusive UTC calendar range
- **THEN** each included public passage retains its user or speaker attribution and order, including later input and linked answers
- **AND** undated entries are marked when unfiltered and excluded from date-restricted views

#### Scenario: Leave out a passage

- **WHEN** a person identifies one passage to omit
- **THEN** the reviewed selection omits that passage without repeating its wording in labels or summaries
- **AND** an unmatched omission cannot yield an apparently successful document

#### Scenario: Confirm the reviewed bytes

- **WHEN** the same result is confirmed at a new local path
- **THEN** a single self-contained document presents the reviewed prose and revision without raw records, active code or external dependencies
- **AND** markup in the text is literal, and Kuru's contributions are identified as computational interpretations

#### Scenario: Refuse unexpected publication

- **WHEN** the revision or rendering changes after preview, or the destination already exists
- **THEN** no new selection is published and any previous file stays intact

#### Scenario: Private records coexist

- **WHEN** the project also holds private histories, hidden reasoning, state reports, mode-specific records, attachment bytes, pending work and candidates
- **THEN** those contents stay out of the preview, manifest and final document
