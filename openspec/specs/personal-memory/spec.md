# personal-memory Specification

## Purpose

Bind durable personal records to the checked identity of a private Kuru data
directory while each project retains its own sessions, history and state.

## Requirements

### Requirement: Distinct checked memory scopes

A storage address SHALL identify exactly one canonical project or personal scope by a lowercase SHA256 digest. Personal addresses SHALL identify the person's profile or a named store or actor's durable notes under the requested mode, owner and layout. Session, private history, transcript and pool state authority SHALL remain project-only.

#### Scenario: Address binds the complete scope

- **WHEN** two scopes carry the same digest under different prefixes
- **THEN** the actor's note and named-store addresses are distinct and validation against the other scope fails

#### Scenario: A personal scope cannot satisfy an ordinary session grant

- **WHEN** the caller supplies a personal scope in a project memory request
- **THEN** grant construction refuses before a session or private history is selected

#### Scenario: Profile access cannot be inferred from a store name

- **WHEN** a personal store or actor has the name profile
- **THEN** that mode-specific address cannot read or change the person's profile

### Requirement: One checked person per private data directory

Kuru SHALL create a data directory's personal identity only on an explicit request with proof that no personal memory exists. The versioned marker SHALL be checked against the private directory and existing personal inventory. Missing, ambiguous, damaged and mismatched evidence SHALL have distinct failures. Inspection SHALL never generate a replacement or consult project or provider state.

#### Scenario: Two initializers race

- **WHEN** two concurrent callers initialize one unused directory
- **THEN** they resolve the same durable identity and another directory resolves a different identity

#### Scenario: The marker no longer matches retained records

- **WHEN** a marker is removed, duplicated, unreadable or copied from another directory beside retained memory
- **THEN** inspection and initialization fail with the relevant typed refusal before creating or opening a database

#### Scenario: The data directory changes while retained

- **WHEN** a path or marker is replaced after discovery
- **THEN** revalidation refuses a stale binding without modifying either location

### Requirement: Separate checked owner for personal records

The memory service SHALL admit a personal store only after checking the exact private data directory, selected personal scope and retained identity path. Personal and project stores SHALL have independent ownership, physical storage and revision histories. An ordinary project open MUST still verify its canonical project. Personal storage MUST NOT import legacy project rows or be admitted for session ownership.

#### Scenario: Independently authorized projects share a person

- **WHEN** two clients in different workspaces write to the same checked identity
- **THEN** both use one personal store and both acknowledgments survive a fresh attachment after its owner exits

#### Scenario: Identity admission fails before election

- **WHEN** a caller supplies an unrelated marker, data directory, scope or personal path
- **THEN** no client attaches, no owner is elected and no new database is provisioned for the mismatched location

#### Scenario: The service disappears before a reply

- **WHEN** a personal write loses its reply
- **THEN** the existing store's checked owner and exact operation outcome govern recovery without replay or substitution of a fresh store

### Requirement: Bounded personal storage access

A personal view SHALL resolve only its own profile and its mode-specific named stores and durable notes for checked owners. The service SHALL reject project driver, history, state and transcript operations against a personal store. Each personal write SHALL use the selected store's own revision and receipt. Reads SHALL be bounded.

#### Scenario: Project requests cannot acquire personal authority

- **WHEN** an attached personal client submits a foreign address, session request or project state operation
- **THEN** the owner rejects it without publishing a revision

#### Scenario: Two personal data directories

- **WHEN** the same mode and owner writes a note and a shared record in one data directory
- **THEN** a client using the second identity cannot read those rows from its own store

### Requirement: Explicit personal maintenance

The command line SHALL let the person inspect, export, forget and back up their own personal records without loading workspace configuration, activating an account or starting a conversation. Each command SHALL name the selected scope and state what it excludes. The personal selector MUST refuse project-only operations, ambiguous scope combinations and missing stores except for an explicit first profile addition.

#### Scenario: Personal inspection in an unavailable project

- **WHEN** the person selects personal status, recent history, bounded notes or export from a directory with unusable configuration
- **THEN** the command uses only the checked personal store and reports its scope separately from structured output
- **AND** no project or account state is created

#### Scenario: Forget selects a single current record

- **WHEN** the person selects a mode, exact owner or named store and active sequence
- **THEN** only that personal row leaves the active snapshot
- **AND** earlier revisions and same-named rows in other scopes survive

#### Scenario: Personal selector cannot expand project authority

- **WHEN** the command also selects a separate worktree store or requests a project-only operation
- **THEN** it fails before any storage or project activation

#### Scenario: The first profile addition

- **WHEN** the person explicitly adds a profile entry before any personal store exists
- **THEN** a fresh directory may receive a checked personal identity and store without granting a project access
- **AND** existing records with missing, damaged or mismatched identity evidence remain inaccessible

### Requirement: Independent backup and recovery

A personal backup SHALL preserve the complete native dataset and recorded SQL origin. Verification and restoration SHALL check the same personal marker, history and source scope. Restore MUST require an absent target and a fresh live instance. No project remap may convert either kind of image to the other.

#### Scenario: Restore after explicit removal

- **WHEN** the person verifies and restores a matching personal image after purge
- **THEN** the prior records and revisions reopen under the retained identity with fresh owner authority

#### Scenario: A different personal marker or a project is selected

- **WHEN** the backup's personal identity differs from the active marker, or a personal and project scope are mixed
- **THEN** the operation refuses publication even if project remapping is requested

### Requirement: Independently confirmed removal

Project purge SHALL leave personal memory and its identity in place and report how to remove personal records. A separately confirmed personal purge SHALL remove the selected store's managed trees under the existing maintenance and recovery controls while retaining the identity marker, backups, exports and every project.

#### Scenario: A client still has the personal store open

- **WHEN** an active owner cannot retire or a retained directory has changed
- **THEN** purge fails before deleting a live or substituted store

#### Scenario: Scope-specific removal

- **WHEN** the person confirms the personal purge after restoring a backup
- **THEN** only the matched personal store trees are removed and its marker remains available
- **AND** a project purge in the same data directory leaves the personal store untouched

### Requirement: Private personal memory choice per project

Each canonical memory project SHALL have an independent private choice. Only an explicit interactive action MAY enable or disable personal memory for that project. Linked worktrees MUST share the same choice. Missing or unreadable consent MUST grant no access. The switch SHALL bind the exact personal scope and store instance. An external recipient additionally requires checked authorization for this project and store.

#### Scenario: A noninteractive launch comes first

- **WHEN** a project has no answer and a headless, scheduled, served or piped request runs
- **THEN** the request cannot enable personal memory, create its store or record an answer
- **AND** the next interactive launch still asks.

#### Scenario: A project has a parent and linked worktrees

- **WHEN** a person enables personal memory in a checkout
- **THEN** linked worktrees use that choice, and a distinct project below it gets its own choice
- **AND** changing either answer preserves the independent parent-discovery limit.

#### Scenario: A store is replaced or restored

- **WHEN** a project's recorded identity or physical instance fails verification
- **THEN** no personal content is admitted on the old answer and a fresh explicit selection is needed.

### Requirement: Informed interactive selection and destination

After workspace review, the interactive session SHALL show a nonblocking offer for an unanswered project and a brief status after an answer. It SHALL support inspection and changes without sending a prompt or adding a conversation turn. Explicit enablement MAY confirm a named, currently verified recipient shown in the offer. Approval MUST fail closed on stale review, changed recipient or unknown identity.

#### Scenario: The first answer covers a shown recipient

- **WHEN** the person enables memory after seeing the current verified recipient
- **THEN** this single answer permits the same recipient on later launches with the same checked store
- **AND** the project no longer asks on startup.

#### Scenario: The recipient or project choice changes while a review is open

- **WHEN** a command attempts to confirm a stale review
- **THEN** the current recipient gets no new authority from that review
- **AND** inspection can present the current state for a fresh choice.

### Requirement: Bound personal actor context

Only an authorized project, actor and verified recipient SHALL receive scoped personal rows. The rows MUST be labelled, bounded and subject to ordinary visibility and context budgets. The runtime MUST withhold personal access when unselected, unapproved or serving third-party ingress without its own authority. Recheck identity, consent and recipient before sending personal material, including replay after a retry delay.

#### Scenario: An authorized person opens another project

- **WHEN** two independently enabled projects use the same personal store and the same declared identity
- **THEN** that actor can recall its personal records in either project, without acquiring the other's private history or conversation.

#### Scenario: A destination or choice changes

- **WHEN** permission is revoked or the recipient changes before a follow-up send or retry
- **THEN** the pending request cannot dispatch personal material under the old authority.

#### Scenario: Ordinary access is off

- **WHEN** a mode declares personal locations but the project has no answer, the person turned it off or a client lacks local authority
- **THEN** the operation reads no personal records, grants no personal writes and does not initialize personal storage.

### Requirement: Explicit personal note writes

A private or shared personal write SHALL name personal scope and check its destination against the current actor grant before a mutation can begin. It MUST preserve originating project, session, writer and mode evidence. Lost replies MUST use the personal store's receipt without replay or inferring success from another store. No dream may bypass candidate publication.

#### Scenario: Wrong scope or principal

- **WHEN** an actor asks to write outside the declared scope or lacks the selected store's writer grant
- **THEN** neither store receives that note.

#### Scenario: A reply is lost

- **WHEN** a personal append has an uncertain result
- **THEN** settle it from the original receipt or report uncertainty without issuing a replacement write.

### Requirement: Personal consolidation belongs to the whole dream

A dream that includes personal summaries SHALL stage them in the exact approved personal store on an isolated candidate. Its project records MUST stay on the project candidate. Both candidates SHALL reconcile with independent live work before publication. The runtime MUST withhold personal material if the project, actor, store or recipient no longer qualifies. Ordinary project-only dreams SHALL continue without a personal store.

#### Scenario: A declared part consolidates across projects

- **WHEN** a dream with project and authorized personal writers succeeds
- **THEN** a second enabled project can read the declared actor's new personal summary
- **AND** project-only summaries, membership and conversation stay in the original project.

#### Scenario: Another client writes during a dream

- **WHEN** either live store advances during preparation
- **THEN** publication preserves independent work in both stores or refuses the complete dream.

#### Scenario: Undo changes membership

- **WHEN** a project undoes a published dream that also recorded personal summaries
- **THEN** the project records its compensating revision and the personal revision and records remain unchanged.

### Requirement: One attributed profile per person

The checked identity SHALL have one separately addressable profile of facts, preferences and standing requests. Each record MUST have a stable number, an author and origin. Bounded inspection SHALL support human additions, corrections, confirmation and explicit forget. Corrections MUST retain the original author and name the editor. Forget MUST provide a receipt and preserve revision history. Personal export, backup, restore and purge MUST cover the profile.

#### Scenario: Two projects, one person

- **WHEN** separately authorized projects open the same identity
- **THEN** the same profile record is available in both, while their project notes stay separate
- **AND** a different identity has an independent profile

#### Scenario: A person changes an entry written by a part

- **WHEN** the person replaces an active entry and later forgets it
- **THEN** the replacement identifies the editor and preserves the original source
- **AND** the selected number leaves current reads without changing other entries or prior revisions

#### Scenario: A person reviews a suggestion

- **WHEN** a person inspects and confirms a suggestion from a part
- **THEN** publication binds the reviewed revision, source, any correction target and current approved recipient
- **AND** changed evidence, stale consent or a changed recipient prevents confirmation

#### Scenario: A response goes missing

- **WHEN** a profile operation loses its reply
- **THEN** only the selected personal owner's matching operation receipt may establish the result, without issuing a replacement write
