# Spec Delta

## MODIFIED Requirements

### Requirement: Ordered unsent input during terminal work

The terminal SHALL preserve shell drafts for idle submission. Enter offers an ordinary message to a running prompt. F9 queues it for a separate turn. During other work both keys queue. Show order, previews, waiting state, keys and selection. Support discard and take-back. Keep unsent text out of memory, prompt history, review and model requests. After success, including limited turns, dispatch waiting messages before the queue and new submissions.

#### Scenario: Review takes priority
- **WHEN** an instruction or permission review is pending
- **THEN** queue controls and submission leave the draft and all waiting entries in place, and approval scope is checked again on each later dispatch.

#### Scenario: Separate queued turns
- **WHEN** two prompts were queued for separate turns and another draft is being edited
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

#### Scenario: Two ways to send
- **WHEN** a person uses F9 then Enter on different messages during a held model request
- **THEN** a visible waiting addition precedes the separate queued message. Only the Enter submission may enter the running turn. Slash commands follow the command registry and never join.

#### Scenario: No eligible request remains
- **WHEN** the current turn completes before an offered message can enter
- **THEN** the message starts its own turn once ahead of the separate queue. On cancellation or failure unsent messages return to the draft with their paste data.

#### Scenario: Hook refuses the addition
- **WHEN** the configured pre-turn check denies a waiting message
- **THEN** the reason is visible, the original draft returns for editing and the turn continues. The refused message reaches neither a request nor the queue.
