# session-lifecycle Specification

## Purpose
Define durable session identity, reversible lifecycle, settled public transcripts,
bounded fork and export, and the CLI/TUI controls that expose them without
confusing session history with shared project memory.

## Requirements

### Requirement: Durable session catalog and reversible lifecycle

The memory store SHALL maintain a versioned catalog for every canonical-project session with stable identity, mode, label, creation and update order, lifecycle state and exact fork provenance.

#### Scenario: Operate on the session catalog
- **WHEN** a caller lists, creates or changes the lifecycle of a stored session
- **THEN** Rename, removal and restoration MUST be receipt-bearing checked mutations. Removal MUST exclude a session from ordinary listing, continue, picker and resume without deleting or rewriting its public transcript, private actor memory, summaries, notes, usage or version history; restoration MUST make the same retained session resumable again.

#### Scenario: Remove and restore a session
- **WHEN** a caller removes a stored session and later restores its exact retained identity
- **THEN** ordinary listings and resume refuse it while removed, restoration returns the same label, transcript and provenance, and no project memory or historical row is erased.

#### Scenario: Accepted lifecycle reply is lost
- **WHEN** the owner accepts a rename, removal or restoration and its authenticated reply is lost
- **THEN** the retained request identity recovers the one durable outcome without replay, while an unproved outcome fences later mutation rather than being reported as success.

### Requirement: Settled-turn public transcript identity

Each new public turn SHALL carry a bounded session-scoped turn identity, an ordered typed user entry, one pending/completed/interrupted settlement state and, when settled, the exact stable speaker identity and typed public terminal entries.

#### Scenario: Identify a message in a settled turn
- **WHEN** Kuru writes or reads a public transcript record
- **THEN** The pending admission and user entry MUST become durable together. Completion or a terminal interruption after possible dispatch MUST settle the turn and advance the session's public head atomically.
- **AND** A safe pre-dispatch interruption MUST retain its one visible durable marker on the pending turn so the same logical turn can complete without another user entry; it MUST remain distinct from a settled answer or fork boundary. A settled turn and its predecessor MUST thereafter be immutable.

#### Scenario: Bind a turn to the raw transcript
- **WHEN** the store admits a new turn or supersedes a previously admitted one
- **THEN** Fresh admission SHALL bind its journal to the exact one-based raw transcript user-row position: the store MUST check the caller's captured namespace row count under the same transaction that writes the pending public turn, raw user entry and journal, refusing a changed count without effect.
- **AND** Safe retries SHALL retain that anchor through interruption markers and intervening turns. Historical journals without a recoverable anchor remain readable, but a consumer MUST NOT guess a raw user row for a changed-input projection.
- **AND** If a distinct later turn supersedes that retryable pending turn, the store MUST settle the marked turn as interrupted before admitting the later user entry.
- **AND** A later exact retry of the older ID MUST use one typed assistant-only continuation node that references the original same-session interrupted node, appends no user/raw row, and attaches to the then-current settled head.
- **AND** The continuation identity and every pending/settled transition MUST remain receipt-bound so reply loss or exact retry cannot duplicate dispatch or transcript content. The original journal/external turn ID MUST remain the retry identity, while the continuation admission uses its own domain-separated stable node identity.
- **AND** Fork selection MUST use the exact stable node ID rather than an external turn ID that can name both the original and continuation. A pending continuation MAY update its predecessor when reactivated after another superseding turn; once settled, its reference, predecessor and content MUST be immutable.
- **AND** This specialized continuation remains part of the same plain predecessor chain and MUST NOT introduce private-history lineage or a general attempt graph.

#### Scenario: Completed and terminally interrupted turns settle once
- **WHEN** a turn durably completes or an interruption after possible dispatch becomes terminal
- **THEN** its exact public entries, settlement kind, speaker identity and predecessor are published once, survive restart and cannot later change from completed to interrupted or vice versa.

#### Scenario: Safe pre-dispatch interruption remains retryable
- **WHEN** interruption wins before possible dispatch and commits the fixed marker
- **THEN** the marker remains visible and idempotent on the pending public turn, fork through it refuses, and the same turn ID may later settle completed with that marker and the answer but no second user entry.

#### Scenario: Older safe ID completes after later turns
- **WHEN** a distinct turn settles after a safe interrupted ID and that older exact ID is later resumed
- **THEN** the original interruption prefix remains immutable, one assistant-only continuation attaches after the intervening settled head, completion appends no user/raw row, and exact retry or lost-reply recovery creates no second continuation or dispatch.

#### Scenario: Retryable continuation is superseded and resumed
- **WHEN** an assistant-only continuation is safely interrupted, a distinct later turn supersedes it, and the older ID is resumed again
- **THEN** the same pending continuation identity is reactivated at the latest settled head without another user row or interruption marker, and only its eventual terminal settlement becomes immutable.

#### Scenario: Pending work remains pending
- **WHEN** a process stops after the user entry is durable but before a completion or interruption settlement is proved
- **THEN** inspection reports the pending turn honestly, export does not invent a speaker or answer, and fork through that turn refuses without changing either session.

### Requirement: Honest legacy transcript migration

The v7 migration SHALL retain every legacy transcript and session byte and MUST leave v6 context-summary, cursor and private-reasoning provenance unchanged.

#### Scenario: Recover history from an earlier layout
- **WHEN** a store contains public conversation records from a legacy version
- **THEN** It MAY associate a row with a session and ordering only from validated durable namespace, catalog or record evidence, and the immutable prefix descriptor MUST retain the exact original session identity with its namespace, source revision and sequence range.
- **AND** A fork MUST copy that descriptor exactly and validate projected rows against the retained original identity rather than the child identity. Missing historical speaker or turn identity MUST be labeled `unknown` rather than inferred from content or current topology.
- **AND** Proven legacy session rows MUST remain visible on resume and session export; unassignable rows MUST remain reachable through existing full-memory inspection and export and MUST NOT enter every new session.
- **AND** A validated pre-v7 safe journal whose proven session transcript is represented only by an immutable legacy-prefix descriptor MUST remain retryable. Its resume checkpoint MUST bind the exact catalog generation, unchanged legacy-prefix descriptor, session-scoped journal key and expected pre-resume journal value in the same transaction.
- **AND** The store SHALL admit one domain-separated assistant-only legacy continuation with no fabricated primary-node reference or user row. It MUST refuse unrelated, changed or unattributed journal state without effect, and its eventual terminal entry SHALL follow the proven legacy prefix while the original bytes and unknown historical turn boundaries remain unchanged.

#### Scenario: Legacy speaker is unknown
- **WHEN** a saved session has ordered transcript rows but no durable historical speaker evidence
- **THEN** the upgraded session remains readable in the same order with unknown speaker provenance, and current actor names are not substituted.

#### Scenario: Ambiguous legacy data remains accessible
- **WHEN** a retained row cannot be assigned to a session from durable evidence
- **THEN** migration preserves it for full-memory inspection, export and recovery while excluding it from ordinary resume, continue and fork projections.

#### Scenario: Proven legacy safe journal resumes without inferred history
- **WHEN** a migrated session has an exact safe pre-dispatch journal but no v7 primary node and the same journal is resumed
- **THEN** one legacy continuation atomically binds the proven prefix and expected journal state, appends no user row, and later completion is visible after the unknown-attribution prefix without changing any legacy byte.

### Requirement: Stable public-prefix fork

Fork SHALL create a new session whose initial public transcript is the immutable prefix ending at one exact completed or terminally interrupted source turn.

#### Scenario: Branch from a public boundary
- **WHEN** a caller forks a conversation at a selected point
- **THEN** Publication MUST validate that the selected turn is settled and reachable from the source session, recheck the source lifecycle generation, copy the source catalog's exact immutable legacy-prefix descriptor when present, record parent session and turn provenance, preserve the parent, and atomically publish the child catalog entry.
- **AND** The child MUST share current project notes, policy-admitted summaries and topology while copying no raw private actor or relationship history; every fork result and later resume MUST disclose that project memory was not rewound.

#### Scenario: Parent and fork diverge after a settled answer
- **WHEN** a session is forked through a completed turn and both parent and child later receive turns
- **THEN** both show the same stable selected prefix followed by independent public suffixes, later parent writes never enter the child, and neither session's raw private history enters the other.

#### Scenario: Interrupted boundary and pending refusal
- **WHEN** a caller selects a terminally interrupted turn or a pending turn carrying a safe pre-dispatch marker
- **THEN** the terminal interruption marker is a valid final prefix entry, while the retryable pending selection returns a definite no-effect refusal and publishes no child.

#### Scenario: Fork of fork survives parent lifecycle changes
- **WHEN** a fork is itself forked and an ancestor is later renamed, removed and restored
- **THEN** both descendant prefixes and recorded source identities remain unchanged and readable, with no recursive dependency on the ancestor's current listing state.

#### Scenario: Cancelled or lost fork publication
- **WHEN** cancellation occurs before fork mutation acceptance or the accepted reply is lost
- **THEN** pre-acceptance cancellation publishes no session, while accepted recovery proves exactly one complete child or retains an uncertainty fence; no partial child is listable or resumable.

### Requirement: Bounded pinned transcript projection

The typed local and managed memory interface SHALL expose row- and byte-bounded session catalog and public transcript pages with exact session, view, captured revision, ordering and opaque continuation identity.

#### Scenario: Read a stable transcript page
- **WHEN** a caller requests a range of messages from one conversation
- **THEN** A page MUST preserve typed blocks and speaker/turn settlement metadata and MUST NOT include raw private histories, private reasoning summaries, context summaries, notes, candidates or another session. Page continuation MUST remain on the captured revision or fail explicitly rather than mix revisions.

#### Scenario: Long transcript pages on one revision
- **WHEN** a session contains more rows or bytes than one managed response permits
- **THEN** bounded pages cover its exact public records once in stable order at one revision, and a concurrent later append is absent from that captured traversal.

#### Scenario: Session projections remain isolated
- **WHEN** two sessions contain distinct typed sentinels and their actors also retain private rows and summaries
- **THEN** each public transcript page contains only its own public entries and no private or sibling sentinel.

### Requirement: One-session Markdown and JSONL export

Session export SHALL stream one selected session's complete captured public transcript in chronological order as Markdown or strict JSONL, with manifest provenance, session and fork identity, turn settlement, stable speaker identity and canonical typed content.

#### Scenario: Export one public conversation
- **WHEN** the user requests a Markdown or JSONL export
- **THEN** Assistant-only continuation records MUST retain their original-turn reference without fabricating or repeating a user entry. Export MUST remain separate from full-memory export, use bounded memory and checked output publication, and MUST NOT silently omit an active pending or legacy entry; such entries SHALL be represented with their honest status and unknown fields.

#### Scenario: Export a long forked session
- **WHEN** a caller exports a fork whose transcript exceeds one page and contains text, tool and interruption content
- **THEN** both formats contain the stable shared prefix and child suffix exactly once in chronological order, identify the source fork and current-memory sharing, and decode without private-history rows.

#### Scenario: Output publication fails
- **WHEN** a selected output path changes identity or publication fails after export traversal begins
- **THEN** no partial final export is presented as complete, the source session is unchanged and bounded staging is cleaned or reported for recovery.

### Requirement: Deterministic resume and continue

Exact resume MUST select a nonremoved session in the canonical project and obtain its checked driver before actor, provider or tool work. `--continue` MUST select the most recently updated nonremoved session of the opened workspace by durable catalog order with a stable identity tie-break. A session MAY only run on its checked workspace. Every new invocation MUST start a fresh permission-grant session.

#### Scenario: Continue chooses the durable latest session
- **WHEN** the project contains newer removed sessions and newer sessions from another checkout
- **THEN** continue deterministically selects the most recently updated active session of the opened workspace and never restores a removed session.

#### Scenario: Continue finds no match
- **WHEN** no active session belongs to the opened directory
- **THEN** continue fails clearly and points to the project's other sessions. Earlier rows without a workspace count only for the project's own directory.

#### Scenario: Resume does not inherit authority
- **WHEN** a fresh process resumes, continues or runs a fork whose previous process held session-only tool permission
- **THEN** the transcript and session mode resume after checked claim acceptance but the permission requires fresh admission under the new process.

#### Scenario: Fresh and concurrent sessions
- **WHEN** ordinary new invocations have no explicit selector
- **THEN** each creates a fresh session, distinct sessions may run concurrently and a second driver for the same session is refused.

#### Scenario: Busy explicit selector
- **WHEN** resume or continue selects a session driven by another process
- **THEN** it refuses before private actor context or provider dispatch, preserves the deterministic selected identity in its diagnostic, and does not start a silent replacement session.

### Requirement: Consistent CLI and TUI session management

CLI session commands and the TUI picker SHALL use the same typed catalog, live-presence and mutation results for list, rename, remove, restore, fork, resume, continue and export.

#### Scenario: Manage a conversation from either interface
- **WHEN** a user invokes a session management action in the CLI or terminal
- **THEN** The picker MUST distinguish ordinary and removed sessions, expose settled fork boundaries, distinguish known live presence from unknown presence, and provide actionable driven, changed, pending, missing, removed and uncertain diagnostics without making a provider request.
- **AND** Existing CLI listing array shape MUST remain compatible while safe per-row presence metadata is added. Cancelling the picker's inline rename editor before submission MUST restore the composer input saved when that editor opened.

#### Scenario: Picker and CLI observe the same lifecycle
- **WHEN** a session is renamed, removed, restored or forked through either surface and the other surface reopens the project
- **THEN** both show the same identity, label, status, provenance and transcript and neither lifecycle action invokes a provider.

#### Scenario: Independent ordinary conversations
- **WHEN** two ordinary invocations start from the same project without resume selectors
- **THEN** both are admitted to distinct fresh sessions on one memory owner, each surface identifies its own selection, and a second driver requesting either active session is refused. A client explicitly attached to an existing host may observe its current session without taking a driver claim.

#### Scenario: P30 admission remains absent
- **WHEN** a historical P11 caller without validated session claims attempts another conversation while the project has an active driver
- **THEN** ordinary inspection remains available where its compatible read-only authority permits it, but that caller cannot infer a live-session claim, admit an unclaimed second driver or attach to the active session through a storage connection.

### Requirement: Atomic checked selection and claimed lifecycle exclusion

Session selection SHALL prepare and validate its target without changing the selected session, grant context or admitted actor snapshot.

#### Scenario: Change the selected session
- **WHEN** a client selects a session or seeks to change one under a driver claim
- **THEN** The owner's final catalog check and claim switch MUST occur atomically under its existing write guard, checking the exact old claim and captured target catalog. A typed refusal MUST preserve usable old selection and ownership.
- **AND** Uncertain or accepted-but-unpublished selection MUST fence driver work and remain explicitly pending until exact recovery or checked restoration; it MUST NOT masquerade as unchanged usable selection. New/fork failure MAY retain an honest durable unselected catalog row, but local selection MUST publish only after required persistence and ownership are proved.
- **AND** Native old-session exclusion MUST remain held while target preparation or checked restoration is unresolved.
- **AND** Catalog lifecycle mutations MUST consult driver ownership under that same owner guard in addition to their existing generation/receipt checks. Rename and fork MUST refuse a different active driver; removal MUST refuse any driven session. Frontend current-session checks alone MUST NOT enforce this rule.
- **AND** A driver's own allowed rename/fork MUST retain existing checked lifecycle and private-history semantics.

#### Scenario: Catalog changes while selection is staged
- **WHEN** a target generation, lifecycle or retained catalog tuple changes after it was prepared
- **THEN** final owner selection refuses without releasing the old claim, resetting permissions, publishing target context or dispatching a provider.

#### Scenario: New or fork selection fails
- **WHEN** catalog creation or fork commits but later target validation, selection or persistence fails
- **THEN** the durable row is reported honestly if retained, old selection remains usable only with proved restored ownership, and unresolved accepted selection stays fenced rather than silently publishing a new session.

#### Scenario: Lifecycle command races a live driver
- **WHEN** another caller attempts rename, fork or removal against a driven session through the managed memory API
- **THEN** the owner refuses the unauthorized mutation before effects or receipt, even if the caller bypasses the TUI, and the driver keeps its exact session and history.

### Requirement: Repeatable complete session traversals

Each listing, export and fork boundary traversal SHALL read one captured project revision through completion despite concurrent writes. Listing MUST use matching label, order, mode and runtime state. Presence is a separate live observation. A captured traversal MUST NOT grant a driver or authorize a write.

#### Scenario: Live writes between pages
- **WHEN** another session commits between pages or before the listing joins its runtime metadata
- **THEN** the listing, export and boundary rows each cover exactly their captured revision with no new record, omitted prefix or mixed state

### Requirement: Progressing public history

A validated public traversal or fork SHALL have no fixed elapsed limit while advancing. A stalled query, broken chain or cycle MUST fail. Publication MUST still validate current ownership, source and settlement and commit at most one child per request.

#### Scenario: Deep and concurrent forks
- **WHEN** independent requests select the oldest, middle or newest settled turn, including on another fork
- **THEN** each successful child has exactly the selected public prefix and distinct identity, and an interrupted write reconciles to that single child or no child

### Requirement: One session picker with named forks

Bare `/resume` and `/sessions` SHALL open the same picker. Exact resume MUST remain available. Picker boundaries SHALL show bounded public words and speaker when present. A person can choose a name before creation or accept a source-derived default. Listings SHALL present readable single-line names and keep stable identities for actions.

#### Scenario: Browse and name without losing the draft
- **WHEN** a person opens the picker over an unsent draft, chooses a settled turn and enters a name
- **THEN** the new session shows that name on the next listing and explains the shared project memory, and cancelling the editor leaves the draft and source unchanged

### Requirement: User shell evidence in session history

Each completed composer command SHALL append one distinct settled user evidence record to its checked session, preserving recognizable-secret filtering of command and output before storage or projection. It SHALL have a stable occurrence identity, no assistant speaker or pending turn and no impact on turn counts. Subsequent prompts SHALL see the labelled entry through ordinary public visibility and context limits.

#### Scenario: Repeat and resume

- **WHEN** a command is repeated with the same output and the user reopens or forks the session
- **THEN** each occurrence keeps its own identity and session provenance on the public chain. Neither produces an actor tool message, private history, prompt recall entry or new speaker.

#### Scenario: Prompt after evidence

- **WHEN** a person's next prompt follows a command, including the first prompt of a session
- **THEN** public context can show the bounded, labelled user command and result under the mode policy. Neither raw recognizable secrets nor a provider tool-call identity enter context.

#### Scenario: Checked publication

- **WHEN** a stale driver submits evidence, publication is uncertain or an incompatible peer tries to read the new record
- **THEN** checked ownership and compatibility failures prevent mistaken success. A confirmed append advances the public head with the matching user row atomically, and recovery never re-executes the command.

### Requirement: Ordered additions on a pending public turn

The checked session checkpoint SHALL attach each accepted message to the exact pending node before any model request carries it. Record the original text and request boundary once in order, independently of initial or continuation admission. Preserve earlier markers, speaker, settlement, private rewrite provenance and the existing retry identity. Keep older records readable. Older readers MUST refuse an unsupported format intact.

#### Scenario: Acknowledgement and replay
- **WHEN** an accepted checkpoint is retried, cancelled, loses its reply or the turn later fails
- **THEN** the message is never added again or automatically sent as fresh input. Unproved outcomes remain explicit. Unsent messages are recoverable.

#### Scenario: Reopen and copy
- **WHEN** a completed turn with additions is resumed, forked, exported or retried exactly
- **THEN** the public addition appears at its original place in that turn, labelled as added. No second prompt admission, provider request or tool call is needed to replay a completed answer.

#### Scenario: Mixed revisions
- **WHEN** one session holds ordinary records beside turns with additions
- **THEN** ordinary records retain their original encoding. A reader that understands only the old format cannot read and silently replace a turn containing additions.

### Requirement: Durable session workspace identity

Creation and fork in a checked workspace MUST include that workspace's origin in the same catalog transaction as the new session. The origin SHALL be immutable across later mutations and participate in exact driver selection. A stored path MUST NOT supply filesystem, configuration or permission authority. Catalogs and historical exports MUST preserve older records without assigning a guessed identity.

#### Scenario: Fork at the caller's checkout
- **WHEN** a session started in one checkout is forked into another checked workspace of the same project
- **THEN** the child records the destination origin and its public fork boundary, while the source retains its own origin and generation.

#### Scenario: Reject a mismatched workspace
- **WHEN** creation is requested with a changed directory or a workspace belonging to a different project
- **THEN** creation fails before any new catalog record or revision becomes visible.

#### Scenario: Upgrade a catalog with earlier sessions
- **WHEN** the owner upgrades a project with existing sessions
- **THEN** their catalog, public history and older revisions remain readable with absent workspace metadata and a record requiring an origin cannot silently lose it.

### Requirement: Session workspace labels

The session list and picker SHALL identify the workspace of every displayed session. An unavailable checkout MUST remain visible for inspection, export and fork into the caller's workspace. Missing or substituted workspaces MUST NOT authorize session execution in another directory.

#### Scenario: Checkout disappears or moves
- **WHEN** the repository record and matching checkout move together or the linked directory disappears
- **THEN** the listing shows the checked new location or identifies the missing checkout. A failed selection keeps the original driver and tools.

### Requirement: Checked cross-workspace resume

An exact CLI or TUI resume in another available worktree SHALL name and use the session's verified workspace. Kuru MUST review that workspace's own configuration, instructions, tools, grants and account destination before dispatch. The target MUST match the current project, store, live generation and selected catalog row. Refusal MUST preserve an existing terminal's active session.

#### Scenario: An invocation crosses checkouts
- **WHEN** a session stored in another checkout is selected by ID or through the picker
- **THEN** the tool root, configuration, commands, instructions, file checkpoints and trust belong to the target. Explicit invocation overrides remain in force. A one-time source approval and source grants confer no target permission.

#### Scenario: Changed or denied destination
- **WHEN** a target disappears, its Git identity or catalog changes, or the target review is refused
- **THEN** no substitute workspace, driver, store or provider may proceed. A running terminal keeps its original claim and authority.

#### Scenario: Successful terminal handoff
- **WHEN** a reviewed target is admitted while the terminal already holds another session
- **THEN** the former session releases its claim after the new admission. New subscriptions use the selected session. Unsent input stays available without becoming a turn.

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

### Requirement: Preserve the public exchange with the asking part

Kuru SHALL persist the question, its part identity and the person's answer or dismissal on the checked pending public turn before continuing with the result. It MUST retain ordering and settlement across interruption, resume, fork and exact retry. Later part access SHALL follow the mode's public visibility.

#### Scenario: One ordered exchange

- **WHEN** a person responds during work
- **THEN** the reopened transcript names the asking part, question and response in their original place, separately from added prompts
- **AND** private reasoning, external protocol forms and synthetic composer history entries are absent

#### Scenario: Reconciliation and replay

- **WHEN** the reply to an exchange checkpoint is lost or a completed turn is retried
- **THEN** the exact persisted evidence can confirm the exchange without repeating the prompt
- **AND** missing or changed proof cannot authorize continuation or overwrite another pending node

#### Scenario: Old and new records

- **WHEN** the store holds both earlier additions and question exchanges
- **THEN** older records retain their existing interpretation and an invalid exchange fails closed

### Requirement: Checked origin on a public channel turn

Each public channel prompt SHALL retain the checked channel and conversation through admission, settlement and export. The marker MUST be distinct from the wording sent to the model and from private authorization and delivery details. Existing ordinary and legacy turns MUST keep their current encodings and labels.

#### Scenario: Reopen the original or a fork

- **WHEN** a person reads the settled turn in its session or a fork inheriting the entry
- **THEN** the public transcript identifies the channel and conversation alongside the prompt
- **AND** Markdown and JSONL preserve that identification without a delivery secret.

#### Scenario: Interruption and settlement

- **WHEN** an admitted channel prompt appears pending, interrupted or complete
- **THEN** its marker remains bound to the original public entry and ordered additions remain distinguishable
- **AND** reloading the session cannot infer a missing marker from the text.

#### Scenario: Unknown, malformed or downgraded evidence

- **WHEN** a reader does not support the public encoding, its source fails validation or its format tag changes
- **THEN** it refuses the record without silently dropping its origin on a later write.

### Requirement: Durable public admission time

The managed store SHALL record its UTC time at fresh admission of a public user turn or shell evidence. The original entry SHALL retain that time across interruptions, added input, settlement, forks and retries. An earlier record without a time SHALL remain readable and undated.

#### Scenario: A request outlives its process

- **WHEN** a request is admitted, interrupted, resumed and settled
- **THEN** checked transcript reads after restart retain its original time and a fork reads the same time
- **AND** later additions and a linked continuation do not create a second user admission

#### Scenario: Old public history remains available

- **WHEN** an undated public entry is read or an older pending turn settles
- **THEN** no clock, commit date or related turn supplies a guessed time
- **AND** a malformed new envelope fails the checked read

#### Scenario: Explicit shell evidence

- **WHEN** a completed shell command joins a public transcript
- **THEN** its own admission is dated and its existing role, redaction and ordering remain unchanged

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

### Requirement: Recent conversations on welcome
The interactive welcome SHALL offer a bounded newest-first selection of other active conversations from the current workspace. It SHALL show a public prompt preview, the saved mode and available admission time without blocking the first frame. Selecting a displayed row MUST use normal checked session resume.

#### Scenario: Recognize and resume
- **WHEN** the welcome screen has room and eligible saved conversations
- **THEN** each visible row identifies the conversation and clicking it targets that session without sending the draft or copying an old prompt into the composer

#### Scenario: Limit automatic history exposure
- **WHEN** the current session, removed sessions, other workspaces, private messages or an unavailable lookup would otherwise contribute content
- **THEN** the welcome omits them and ordinary typing and session picker access remain available

#### Scenario: A displayed entry becomes unavailable
- **WHEN** a displayed conversation is removed or claimed before a click
- **THEN** the existing selection checks prevent a silent switch or fallback to a different session
