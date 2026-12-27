## ADDED Requirements

### Requirement: Bind ordered images to the original user entry

The retry identity of a local image submission SHALL include an unambiguous binding to its ordered prepared bytes. Kuru SHALL retain the image blocks in the durable message. It SHALL reuse completed outcomes only for the exact input and recover an interrupted safe retry from checked session evidence. A text-only journal SHALL continue to identify a text-only submission.

#### Scenario: A changed request reuses the ID

- **WHEN** a caller removes, changes or reorders images while retaining the same session, text and turn ID
- **THEN** Kuru refuses the mismatch without appending a second entry or dispatching

#### Scenario: Local retry after a safe interruption

- **WHEN** an image submission stops before possible dispatch and the person retries it
- **THEN** the exact original images accompany the request even if the source is gone, and missing or ambiguous stored evidence stops the retry

#### Scenario: A durable prefix is reused

- **WHEN** a completed image turn survives resume, note removal, compaction and a session fork
- **THEN** the same ordered image blocks remain in the retained conversation and its typed export, and project purge removes the project's stored copies
