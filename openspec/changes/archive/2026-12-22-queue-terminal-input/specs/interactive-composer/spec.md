# Spec Delta

## ADDED Requirements

### Requirement: Ordered unsent input during terminal work

The terminal SHALL queue literal input during any operation, including compaction and dreaming. It SHALL show order, previews and selection and support discard and take-back. Following a successful result, including a limited turn, it SHALL submit the next entry normally before new input can overtake it. Waiting input MUST stay out of memory, provider requests, prompt history and permission review until dispatch.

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
