## ADDED Requirements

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
