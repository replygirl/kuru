# Spec Delta

## ADDED Requirements

### Requirement: Correct one retained note

A person SHALL be able to replace the text of one selected live note through a provider-free command or terminal action. Both paths MUST use the notes view’s exact identity and mode rules and return a common receipt naming the mode, identity and sequence, the original retained in history, and the unchanged summaries, other dream notes and conversations that may still reflect it.

#### Scenario: Exact change

- **WHEN** the person edits a retained part’s or relationship’s signed note sequence
- **THEN** one live revision changes that wording, preserving its role, position and sequence.
- **AND** earlier revisions, all other notes, conversations, topology, summaries and an in-progress dream remain intact.

#### Scenario: Refusal before publication

- **WHEN** a note is stale, missing, outside the selected owner or mode, or supplied on a candidate or read-only view
- **THEN** the operation refuses without advancing the live revision or changing another row.
- **AND** the same applies to an unknown identity, non-note location, empty or unchanged replacement.

#### Scenario: Lost edit reply

- **WHEN** a caller loses the reply to a service edit
- **THEN** existing durable request evidence settles the exact outcome before any further mutation.
- **AND** neither a retry of the edit nor a forget and append pair is used to infer success.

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

### Requirement: Distinct terminal note actions

The terminal notes view MUST offer editing and the existing selected-note forget as separate deliberate actions. Selecting, modifying, canceling or completing an action SHALL preserve the independent composer draft and keep note text out of submitted prompts and recall.

#### Scenario: Edit then forget

- **WHEN** a person corrects one selected note and forgets a different note
- **THEN** the terminal displays the CLI edit receipt and a distinct existing forget receipt.
- **AND** the first note remains with replacement wording and the second is absent from active notes.
