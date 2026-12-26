## MODIFIED Requirements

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

## ADDED Requirements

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
