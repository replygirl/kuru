# tool-cards Specification

## Purpose
Present admitted tool calls as bounded interactive cards with safe external output, checked recorded file diffs and truthful partial, settled or unavailable details while preserving actor privacy and runtime ownership.

## Requirements

### Requirement: Cards represent final admitted tool calls

The interactive TUI SHALL render distinct tool cards from final admitted call identity after pre-tool rewrites, with stable admission order and truthful pending, completed, denied, failed, cancelled or unavailable outcomes.

#### Scenario: Create a tool card
- **WHEN** the runtime admits a tool operation for presentation
- **THEN** A provider's provisional or terminally omitted call SHALL NOT create an admitted card or dispatch. Card identity SHALL include the initiating session, turn, actor, invocation and call; selected-speaker changes and reverse settlement SHALL NOT change ownership. Card presentation SHALL NOT repeat the final assistant answer.

#### Scenario: Same-name calls settle in reverse order
- **WHEN** two admitted calls share a tool name and the later call settles first
- **THEN** their distinct identities and admission order remain stable and only the matching card settles.

#### Scenario: Discarded provider scaffold
- **WHEN** streamed scaffolding is absent from the terminal authoritative call set
- **THEN** no admitted card or effect is invented.

### Requirement: Private bounded details and honest replay

Tool cards SHALL offer independently collapsible bounded external-tool output through a private presentation projection.

#### Scenario: Inspect a tool card
- **WHEN** the terminal displays current or replayed details for an invocation
- **THEN** Cognitive and peer operations, including `peer_send`, `relate`, `state_report`, `remember` and `a2a_send`, SHALL expose only identity and outcome metadata, never their argument or result bodies. Presentation SHALL preserve existing result projection/redaction and public three-key event, journal and TurnOutput contracts.
- **AND** Retained detail count, aggregate bytes, partial previews and queued updates SHALL have fixed bounds with visible omissions; no hidden card collection SHALL grow across a long session. Historical or exact replay SHALL not redispatch effects or imply unavailable transient bodies, receipt identity or admission order are known.
- **AND** Repeated or late updates SHALL not undo a settled state or duplicate an answer.

#### Scenario: Historical metadata has no saved body
- **WHEN** a recorded outcome is replayed without current-session detail
- **THEN** its known identity/outcome remains truthful, unavailable details are stated explicitly and no provider or tool is called.

#### Scenario: Detail window reaches capacity
- **WHEN** calls exceed the bounded retained detail window or updates are omitted
- **THEN** the user sees the omission/unavailable state, execution continues normally and retained presentation memory stays bounded.

#### Scenario: Private cognitive invocation
- **WHEN** a peer or cognitive call contains private text or state
- **THEN** neither expanded cards, arguments, partial previews nor terminal output disclose that body.

### Requirement: Practical interactive tool presentation

Cards SHALL preserve usable selection and expand/collapse controls at 80 and 120 columns, correct transcript scroll clamping and existing approval, picker, composer and compaction-notice priorities. Partial or truncated output SHALL be visibly distinguished from a settled result. Cancellation SHALL retain a truthful cancelled/incomplete presentation without accepting later preview updates as completion.

#### Scenario: Resize during a noisy admitted shell call
- **WHEN** a partial shell preview is expanded, resized and cancelled
- **THEN** both widths retain usable controls, safe partial state and the settled cancellation marker without duplicate answer or stale active preview.

### Requirement: Navigate selected calls and inspect retained results

A collapsed card SHALL summarize the call in one line with its target, outcome
and available result size where known and public. Selection in either direction
MUST bring the selected card into view. Expansion SHALL present retained
external results by shape and visibly mark hidden detail, with a way to read
more. Card controls MUST preserve the draft, modal priorities and privacy and
MUST NOT dispatch a tool or recover private output.

#### Scenario: Read external results

- **WHEN** a user opens a search, listing, file, shell, web or MCP card
- **THEN** results show matching lines, paths, pages, status, streams or structured values as appropriate. Unrecognized output stays readable and tabs preserve indentation.

#### Scenario: Focus and privacy

- **WHEN** a user selects an earlier call, expands it, resizes and advances to a later one
- **THEN** each selection scrolls into view at practical terminal sizes without editing the composer. Private calls reveal no arguments, target, result or private cursor.

### Requirement: Read settled changes during a turn

An expanded mutation card SHALL read its checked diff once the call settles,
including while its turn is still running. Context, removal and addition rows
MUST use theme roles and expose change signs and inline emphasis without color.
Recognized file names SHALL select the conversation code classifier. Unknown
file types MUST retain plain diff styling.

#### Scenario: A later call is still running

- **WHEN** a terminal user inspects a settled edit during other work
- **THEN** the checked hunks are readable and any later page remains bound to that same session, card and receipt.

#### Scenario: Named and unknown file types

- **WHEN** source comments, keywords and strings change
- **THEN** both themes distinguish tokens for recognized files and retain the signed rows and inline emphasis with an unsupported file type or disabled color.

### Requirement: Per-call interruption and control

Interactive cards SHALL retain a completed call's outcome across interruption, distinguish cancellation, unstarted and unknown outcomes, and offer a control to stop one running parallel read. The control MUST select the exact active admission and MUST NOT cancel an unrelated call or a whole turn if the selection is stale, serial or already settled.

#### Scenario: Two read cards on interruption

- **WHEN** the user interrupts a wave after a completed card frame appears
- **THEN** completed terminal frames show the completed call alongside its cancelled sibling

#### Scenario: Selection refers to a previous admission

- **WHEN** a previously selected read is no longer running and a later call reuses its provider call ID
- **THEN** a stale cancellation request cannot affect the later call

### Requirement: Identify the active server on MCP cards

A card for an identified MCP call SHALL carry the checked alias and original name and present both within existing terminal and redaction bounds.

#### Scenario: A pending MCP call

- **WHEN** a call is running while the card is visible
- **THEN** a person can distinguish its alias and original name without reading arguments.

### Requirement: Inspect sources for a search

A visible `web_search` tool card SHALL distinguish the query, returned source addresses and any omitted results or failure. Kuru MUST treat the response as untrusted data and preserve the existing visibility checks on private calls.

#### Scenario: Inspect a search

- **WHEN** a person expands a settled search
- **THEN** checked sources within the display budget are identifiable without fetching a page or exposing private part text
- **AND** terminal control characters from a source cannot change the display
