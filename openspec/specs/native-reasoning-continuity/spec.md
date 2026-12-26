# native-reasoning-continuity Specification

## Purpose

Let a part resume its own settled OpenAI requests after a restart. Kuru keeps the provider's encrypted items private and returns them only when the same part, session, model and account can still use the accompanying history.

## Requirements

### Requirement: Private native settlement

For each successful turn-bound part response on a supported native OpenAI route, Kuru SHALL retain the bounded continuation material that the provider supplied. Bind it to the producing part, session, turn, invocation, item order, route, account and model. Store only the native fields needed for continuation. Reuse the assistant message, typed tools, receipts and settled readable summary records for the rest.

#### Scenario: A settled participant

- **WHEN** a deliberating, consulted or speaking part receives encrypted reasoning and a message or tool calls
- **THEN** the private continuation and its assistant record settle together after usage accounting and before tool dispatch
- **AND** any accompanying private summaries and pending call marker commit in the same checked write, including across a lost acknowledgement

#### Scenario: No eligible item

- **WHEN** a call fails, belongs to compaction or dreaming, uses an unsupported provider or supplies no native reasoning
- **THEN** it contributes no stored continuation
- **AND** the existing accounting and private summary rules continue to apply

### Requirement: Checked continuation from admitted history

A request SHALL carry eligible, complete provider groups from its own admitted, unsummarised history in provider order, including after reopening the same session. The producer, session, route, account, model and complete group MUST match. Kuru MUST leave withheld items stored. Neither an incomplete group nor similar text or IDs from another source SHALL supply native context.

#### Scenario: Reopen and retry

- **WHEN** the same part is eligible on a later turn after restart or on an exact retry with proved absence of dispatch
- **THEN** its request carries the same settled reasoning and ordered companions as in an open session, each once
- **AND** a completed retry uses the existing answer without a provider call and a possibly dispatched interruption still refuses

#### Scenario: Boundaries and changed evidence

- **WHEN** the endpoint, account, model, actor or session changes, a fork opens, history is withheld, or a companion is absent or altered
- **THEN** that native group remains absent
- **AND** a later eligible request with complete evidence can use it again

#### Scenario: Compacted history

- **WHEN** compaction advances the producer's summary cursor
- **THEN** subsequent calls omit the covered groups while the original records remain in memory and backup

### Requirement: Optional request budget and refusal

Stored continuation SHALL yield to required instructions, current input, live tool continuation and the actual context and transport limits. Omit complete groups and report omissions in context accounting. Only an explicit stored-item refusal before output MAY trigger one additional request without stored groups, with a visible notice and the same permissions, usage and attempt accounting.

#### Scenario: A bounded request

- **WHEN** only some historical groups fit
- **THEN** the connector measures the selected groups using the actual wire shape, preserves live call order and outputs, and reports omitted groups

#### Scenario: Invalid historical item

- **WHEN** the provider rejects a stored item before any output
- **THEN** the connector continues once without historical items and issues a notice
- **AND** it neither reruns tools nor repeats work after ambiguous transport failure, partial output or a second rejection

### Requirement: Private storage and disclosure

Native reasoning MUST stay opaque to display and export. Project backup, restore and sealing conversion SHALL preserve its exact contents and owner. Older stores without native records SHALL remain readable. Explicit project purge MUST remove these records with their project.

#### Scenario: Inspect a resumed conversation

- **WHEN** a person reads the transcript, command output, terminal, events, debug ring, diagnostics or exported data
- **THEN** no continuation payload or private provider coordinates appear and ordinary text and authorised receipts remain available
- **AND** memory export reports the number of excluded continuation records

#### Scenario: Linked and standalone summary records

- **WHEN** the same memory export contains a linked reasoning summary and an independent summary
- **THEN** the linked row retains its key, order and text without the continuation item ID
- **AND** the independent summary retains its original fields

#### Scenario: Storage lifecycle

- **WHEN** an older store upgrades or a project with continuations is backed up and restored
- **THEN** old messages remain readable without invented items and restored records retain their original identities
- **AND** explicit project purge leaves no current records available
