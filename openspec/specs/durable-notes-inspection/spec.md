# durable-notes-inspection Specification

## Purpose
Define provider-free, bounded inspection of durable identity notes through the
runtime, CLI, and TUI while preserving namespace, revision, and identity
boundaries.

## Requirements

### Requirement: Provider-free bounded durable notes view

The runtime SHALL provide a public read-only `NotesView` for the selected live mode and identity using its validated active notes location. It SHALL contain the resolved `Mode`, canonical identity ID, chronologically ordered durable note messages, the requested limit, and a `truncated` boolean. The reader SHALL NOT construct or save a `Harness`, start a provider, grant tools, construct prompts, or read a candidate or historical revision view.

#### Scenario: Notes remain separate from peer conversation
- **WHEN** an isolated live store contains different markers in an identity
  conversation namespace and its `/notes` namespace
- **THEN** the notes view returns only the note marker and its preserved
  role/content, with neither marker introduced into provider input or a prompt

#### Scenario: Bounded result reports omitted older notes
- **WHEN** an identity has more notes than a valid requested limit
- **THEN** the reader obtains one additional bounded row, returns the newest
  requested number in chronological order, and sets `truncated` to true

#### Scenario: Complete bounded result remains explicit
- **WHEN** an identity has no more notes than a valid requested limit
- **THEN** the reader returns those notes in chronological order and sets
  `truncated` to false

#### Scenario: Live scope and read-only behavior

- **WHEN** a candidate view or a selected mode with no persisted topology is supplied
- **THEN** the reader rejects the request without seeding built-in identities or creating state.

#### Scenario: Layout-aware inspection

- **WHEN** a retained identity has an alternate active notes location
- **THEN** the reader selects only those notes and leaves the history and descriptor unchanged.
- **AND** the reference layout still resolves `{scope}/{mode}/identity/{id}/notes`.

### Requirement: Current-mode human identity resolution

The notes reader SHALL load topology only for the caller-selected current mode.
An exact ID of any part or relationship present in that topology SHALL resolve,
including an inactive archived part; a non-exact input SHALL use the existing
active routing resolution rules. It SHALL reject an unknown or ambiguous input
and SHALL NOT search other modes or invent an identity from an archived name or
role.

#### Scenario: Exact archived part remains readable
- **WHEN** the selected mode topology contains an inactive archived part with
  retained durable notes and the caller supplies its exact ID
- **THEN** the view resolves that ID and returns its notes without activating the
  part

#### Scenario: Unknown identity is rejected
- **WHEN** the caller supplies an ID, name, or role that does not resolve under
  the selected mode's existing rules
- **THEN** the reader returns an identity error and reads no other identity
  namespace

### Requirement: Human notes commands preserve read-only inspection

`kuru memory notes <IDENTITY> --limit N` SHALL accept only limits 1 through
1000 and default to 100.

#### Scenario: Inspect notes from a user command
- **WHEN** the person requests notes through a supported interface
- **THEN** It SHALL select mode through the existing explicit
  invocation and saved-preferences configuration rules, open only an existing
  project store through the existing read-only inspection path, and serialize the
  complete `NotesView`. It SHALL fail without creating state when the project has
  no memory.
- **AND** The TUI `/notes ID` command SHALL dispatch through the same runtime
  notes reader with requested limit 100. Existing `/memory ID` behavior SHALL
  remain peer-conversation inspection.

#### Scenario: CLI reads an existing store without provider startup
- **WHEN** an isolated existing project store has durable notes and the CLI is
  configured with an unavailable provider route
- **THEN** `memory notes` returns the notes view without provider construction,
  tool authority, a new session, or a memory write

#### Scenario: CLI fresh inspection creates no memory
- **WHEN** `memory notes` targets a project with no existing store
- **THEN** it returns the existing no-memory error and leaves the configured
  data directory absent

#### Scenario: Legacy-only inspection remains read-only
- **WHEN** `memory notes` targets a legacy-only layout with no current Dolt project store
- **THEN** it reports no current memory, performs no import or directory activation,
  and preserves the original legacy data

#### Scenario: TUI command uses typed notes dispatch
- **WHEN** an isolated TUI runtime receives `/notes ID`
- **THEN** it renders the same bounded notes view for that ID and leaves the
  peer conversation command's result unchanged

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

#### Scenario: A person reverts the wording of a live note

- **WHEN** an approved selective revert replaces wording on a retained sequence
- **THEN** the same revision records a human edit with the previous wording available from that change and the correction evidence bound to the new wording
- **AND** a retained, missing, forgotten or explicitly restored row does not acquire a new edit marker
- **AND** stale or failed reverts leave the existing note and its edit evidence unchanged.

### Requirement: Distinct terminal note actions

The terminal notes view MUST offer editing and the existing selected-note forget as separate deliberate actions. Selecting, modifying, canceling or completing an action SHALL preserve the independent composer draft and keep note text out of submitted prompts and recall.

#### Scenario: Edit then forget

- **WHEN** a person corrects one selected note and forgets a different note
- **THEN** the terminal displays the CLI edit receipt and a distinct existing forget receipt.
- **AND** the first note remains with replacement wording and the second is absent from active notes.

### Requirement: Selectively restore one part's earlier notes

Kuru SHALL preview every proposed change to one retained part's project notes against an exact earlier main revision. A confirmed change MUST add a single compensating revision. It MUST allow excluding individual changes, keep a forgotten note absent unless explicitly restored and treat each later removal as a separately confirmed forget. The receipt SHALL identify the original, target and resulting revisions and each row's outcome.

#### Scenario: Preview and confirm

- **WHEN** a person selects a part and an earlier main revision
- **THEN** the preview names every replaced note, every missing historical note and every later note
- **AND** later notes remain current and absent ones stay absent unless the person explicitly chooses the individual sequence
- **AND** an incomplete or oversized selection cannot be confirmed.

#### Scenario: A later forget is durable

- **WHEN** a person confirms selected later forgets
- **THEN** the receipt includes the ordinary forget evidence for each, and prior revisions remain readable
- **AND** a later preview retains the same protection for notes forgotten by a previous revert.

#### Scenario: Atomicity and scope

- **WHEN** the writer commits against the head in a valid preview
- **THEN** the selected notes retain their stable sequences, roles and session binding at the mode's current published location
- **AND** other owners, conversations, compaction records, state reports, development, membership and relationships stay unchanged
- **AND** the mode's consolidation process never runs.

#### Scenario: Refuse stale or ambiguous confirmation

- **WHEN** a main commit intervenes, the proof or selections mismatch, or the owner or layout is ineligible
- **THEN** Kuru refuses without partial effects.
- **WHEN** the reply is lost
- **THEN** a committed outcome requires the exact existing receipt and the operation is never blindly retried.

### Requirement: Human inspection of held notes

The existing human note reader SHALL preserve private note wording and stable sequence regardless of the item's current standing or influence. It SHALL distinguish marked items by origin and kind without requiring a model request. The terminal MUST keep edit and forget controls usable.

#### Scenario: Barred or weak note

- **WHEN** the person inspects a marked note excluded from an actor's prompt
- **THEN** the identity, sequence, kind and original wording remain available in the existing bounded view.

#### Scenario: A plain earlier note

- **WHEN** the person opens a note with no declared item
- **THEN** no inferred origin or awareness rule changes its text, markers or identity.

### Requirement: Human inspection of transfers and separate accounts

The person SHALL be able to identify a tied note, a current or released carrier and the source of expressly shared wording. A transfer MAY be forgotten explicitly. Kuru MUST refuse to edit a contribution into a different message and keep activity, replay and trace records free of transfer wording.

#### Scenario: Read and forget

- **WHEN** a person inspects a transfer
- **THEN** its source and state are visible on that owner's record while public activity only describes the operation
- **AND** forgetting the active record preserves earlier revision evidence and unrelated notes

### Requirement: Explicit digest removal and remaining influence

The person SHALL be able to inspect a bounded page of digest evidence and forget one selected digest by its ordinary note address. Its receipt MUST name every remaining digest derived from it and warn that those records may still reflect it. The originals become eligible for context subject to other active coverage, current access and normal limits.

#### Scenario: Another digest still covers a source

- **WHEN** a person forgets an earlier digest and a later one covers it
- **THEN** the receipt identifies the later digest and warns about influence
- **AND** a substituting mode still uses the remaining coverage

#### Scenario: The last covering digest is removed

- **WHEN** the person forgets the last covering digest after a later conversation
- **THEN** eligible originals can return without changing the newer conversation
- **AND** a checked selective restore can recover the digest and its evidence

### Requirement: Share only individually selected visible notes

The person MAY select ordinary project notes, including a visible dream episode's wording, by retained part or relationship and sequence for a session document. The exporter SHALL check the selected session's mode and each note at the same committed revision. Human inspection of private records SHALL retain its existing behavior.

#### Scenario: A relationship and a part

- **WHEN** a person includes one available part note and one available relationship note
- **THEN** each is identified as written by that part or relationship, separate from what the person said
- **AND** neighboring or unselected notes and edit history remain private

#### Scenario: The source is withheld

- **WHEN** a selected note is absent, withheld, specific to a mode's private records, outside the project or currently covered by a substituting digest
- **THEN** Kuru refuses the selection without revealing the excluded content or publishing a partial file
- **AND** an ordinary note remains eligible under a policy that keeps originals available

#### Scenario: The selected note is a dream episode

- **WHEN** the person selects one visible episode in that project
- **THEN** preview and export include only its wording and ordinary author attribution
- **AND** session, turn and dream references from its private history remain excluded

#### Scenario: The selected record is a digest

- **WHEN** the person selects a digest itself
- **THEN** the selection is unavailable, even if the mode permits selecting its originals
