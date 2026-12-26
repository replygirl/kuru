# Spec Delta

## MODIFIED Requirements

### Requirement: Inspect edit provenance and control correction notices

The project SHALL retain the author, revision and earlier wording of each note edit in versioned history. A bounded provider-free read MUST resolve that evidence for the selected owner. An actor with notes access SHALL receive the updated text on subsequent reads. Its mode MAY opt into an owner-only notice of a human correction.

#### Scenario: No implicit disclosure

- **WHEN** the person corrects a note and the default mode next assembles context
- **THEN** its owner receives the visible new wording without a change notice or historical wording.
- **AND** other actors receive no private text or notice.

#### Scenario: Optional correction notice

- **WHEN** the mode requests notices and the owner may read its current corrected note
- **THEN** the note includes a correction notice only for that exact owner and wording.
- **AND** the notice grants neither access to hidden notes nor permission to revise them.

#### Scenario: History follows the author

- **WHEN** a user inspects edits under either visibility choice
- **THEN** the result distinguishes human and authorized part edits with each preceding text and revision.
- **AND** historical evidence never becomes ordinary model input.

#### Scenario: A person reverts the wording of a live note

- **WHEN** an approved selective revert replaces wording on a retained sequence
- **THEN** the same revision records a human edit with the previous wording available from that change and the correction evidence bound to the new wording
- **AND** a retained, missing, forgotten or explicitly restored row does not acquire a new edit marker
- **AND** stale or failed reverts leave the existing note and its edit evidence unchanged.
