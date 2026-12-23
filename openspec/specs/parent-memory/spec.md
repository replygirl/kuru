# parent-memory Specification

## Purpose
Define how a session discovers and reads memory from the directories above its project, how a person limits that selection and how Kuru protects each store.

## Requirements

### Requirement: Discover parents of the memory project

Kuru SHALL inspect only existing parent stores in the active data directory, nearest first, along the ancestors of the verified project memory path. Discovery MUST keep the actual workspace, its tools and its approvals unchanged. Repository configuration and prompt files SHALL have no role in choosing the list.

#### Scenario: Worktrees inside and outside the checkout

- **WHEN** a main checkout and two linked worktrees inspect their parents
- **THEN** all three name the same ancestors. Neither linked checkout lists the main checkout as its own parent.

#### Scenario: A directory has no store

- **WHEN** an intermediate directory has no project memory
- **THEN** inspection passes over it without creating memory, and can find a store farther up.

### Requirement: A private directory choice bounds ancestry

The person SHALL be able to stop or allow inheritance at the current project through `kuru memory parents` and `/parents`. The default SHALL allow discovery. A stop MUST exclude every higher directory, including when the stopped directory has no store. Worktrees SHALL use their shared project's choice. Unreadable or inconsistent choices MUST stop discovery visibly.

#### Scenario: Stop at the middle of the path

- **WHEN** a person sets `stop` and inspects in that directory and a child
- **THEN** both show the stop. The child can still see the middle directory's store. Only a private `allow` at that project restores discovery past it.

### Requirement: Read-only inspection is optional

Both parent commands SHALL show the selected directories, whether each could be inspected and the reason for any omission. A probe MUST bind the exact existing store and use committed read-only access, without electing a service, running an upgrade, acquiring a driver or activating a repository's runtime. A refused parent MUST NOT prevent inspection of other eligible parents.

#### Scenario: A store is in use or unavailable

- **WHEN** a running owner is available, a project is under maintenance, a schema needs an upgrade or an activation record is damaged
- **THEN** inspection uses the checked existing owner where possible and reports unavailable stores by directory and reason. The inspection leaves no reader, new revision or schema change.

#### Scenario: A store changes during inspection

- **WHEN** a project or store is replaced between discovery and opening
- **THEN** the earlier selection cannot authorize a replacement. No missing store is initialized.

### Requirement: Parent sources follow the actor's grant

For each actor request Kuru SHALL allow only the same stable identity's notes and cross-session summaries in the active mode, and readable stores declared on both sides. The actual phase and visibility grant MUST permit each source. Parent membership, raw histories, transcripts, state, preferences and working candidates MUST stay out.

#### Scenario: Mixed records in an ancestor

- **WHEN** a parent holds a note, a summary, private history, a transcript, other parts' notes and a declared shared store
- **THEN** the eligible actor receives only its own allowed records and readable store. Other actors cannot see those private records. A part present only in the parent stays there.

#### Scenario: The mode withholds a source

- **WHEN** a phase or knowledge policy denies notes, summaries or a shared store
- **THEN** a grant for another phase, actor, mode or session cannot supply that source.

### Requirement: Optional records keep their source and budget

Kuru SHALL name the parent directory on every inherited record and include those records only as optional context. It MUST count omitted notes and summaries, preserve local content ahead of inherited rows and prefer a nearer parent over a farther one. A project with no inherited rows SHALL retain its existing request projection.

#### Scenario: A small context window

- **WHEN** inherited rows exceed the remaining actor budget
- **THEN** Kuru leaves out farther rows first, counts them and keeps mandatory input and local history. An inherited row alone cannot trigger compaction.

### Requirement: Each store controls its destination

A remote provider MUST receive a parent's content only after that parent's own confirmation for the actual destination. The app SHALL reuse a private choice for the same parent instance and account or provider route across children. Unknown, ambiguous or changed destinations MUST fail closed. No repository or noninteractive operation can grant access.

#### Scenario: Confirm a displayed parent

- **WHEN** the person inspects the list and approves a numbered parent in the terminal
- **THEN** the app rechecks the ordered selection, limit, store identities and destination before recording that choice. A different login, changed list or replacement store requires fresh inspection.

#### Scenario: A child alone has approval

- **WHEN** only the child is approved for the current account
- **THEN** that account receives no parent records. The parent is named as left out with a review action, including during a headless run. A confirmed parent is available to another child on the same account.

### Requirement: One committed parent view per turn

Kuru SHALL read eligible records from one committed revision per parent for a turn, release the reader before inference and refresh on the next turn. A failed or changing parent SHALL be left out visibly. The session SHALL show a brief status indicator. All project writes, dream work, undo, forget, purge, export and backup SHALL remain local to the opened project and communicate that boundary.

#### Scenario: An active parent changes between turns

- **WHEN** a person opens, writes and closes a parent while a child session remains active
- **THEN** the next child turn can read the new note. Local changes and maintenance in the child leave every parent and sibling revision intact.
