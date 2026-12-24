# Spec Delta

## MODIFIED Requirements

### Requirement: Ordered unsent input during terminal work

The terminal SHALL preserve direct shell drafts for idle submission and queue ordinary literal input during any operation, including compaction and dreaming. It SHALL show order, previews and selection and support discard and take-back. Following a successful result, including a limited turn, it SHALL submit the next entry normally before new input can overtake it. Waiting input MUST stay out of memory, provider requests, prompt history and permission review until dispatch.

#### Scenario: Review takes priority
- **WHEN** an instruction or permission review is pending
- **THEN** queue controls and submission leave the draft and all waiting entries in place, and approval scope is checked again on each later dispatch.

#### Scenario: Separate queued turns
- **WHEN** two prompts wait behind a running turn and another draft is being edited
- **THEN** each dispatches in order with its own turn and review scope, preserving the unsent draft, pasted text and cursor.

#### Scenario: Withdraw an entry
- **WHEN** a person selects a waiting entry and discards it or takes it back
- **THEN** it leaves the queue without dispatch and take-back puts its literal text before the draft. Commands require an empty draft for take-back.

#### Scenario: Stop draining
- **WHEN** work fails, is cancelled, switches the session or account, or opens a picker
- **THEN** messages return in order before the live draft, commands appear in full as withdrawn notices, and no further entry runs automatically.

#### Scenario: Quit
- **WHEN** the person quits with waiting entries
- **THEN** the closing status reports the unsent count, no waiting entry starts and no queue is persisted.

## ADDED Requirements

### Requirement: Explicit composer shell submission

The interactive terminal SHALL treat a nonempty command after a leading ! in the user's own idle draft as a direct shell request only on explicit submission. It SHALL provide visible help, permission review, cancellation and bounded redacted feedback. It MUST keep shell drafts out of prompt dispatch, queued messages and literal prompt recall.

#### Scenario: Idle submission

- **WHEN** the person submits a draft beginning with ! at the idle composer
- **THEN** only the rest of the draft requests shell authority. Completion shows labelled user command, stdout, stderr and exit status. No provider request or turn starts.

#### Scenario: Text from another source

- **WHEN** command expansion, a repository instruction, skill, model, queued message, headless or piped input yields leading !
- **THEN** it gains no shell escape. Pasting or editing a draft cannot by itself submit it.

#### Scenario: Console paste with a return

- **WHEN** the Windows console delivers a pasted shell line and a carriage return even under an existing allow
- **THEN** the return stays as a newline in the draft. Only an explicit idle F9 press submits it, with an adjacent hint. On terminals with bracketed paste, only a separate Enter press can submit the draft.

#### Scenario: Busy or empty command

- **WHEN** the draft has no command after ! or is submitted while work is active
- **THEN** the text stays in the composer for correction or later explicit submission. It never runs automatically.

#### Scenario: Cancellation and return

- **WHEN** the user cancels a permission question or a running shell operation
- **THEN** the terminal shows the outcome or cleanup uncertainty without echoing raw command text and restores a usable composer after cleanup.
