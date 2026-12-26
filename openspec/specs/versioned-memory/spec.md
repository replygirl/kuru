# versioned-memory Specification

## Purpose
Preserve private project memory through managed Dolt ownership, atomic revisions,
isolated candidates and recoverable legacy imports.

## Requirements

### Requirement: Managed full Dolt storage

Kuru SHALL use pinned full Dolt for live memory and include the verified official native archive and runtime licenses in its executable.

#### Scenario: Open the bundled database
- **WHEN** the application prepares real memory for a project
- **THEN** It MUST provision the matching engine locally without a compiler, separate installation or runtime download, including on a first offline launch. It MUST reject unsafe archives and corrupt executables before execution and SHALL NOT silently fall back to SQLite.
- **AND** Existing verified caches MAY be reused; warm opens MUST verify their complete pinned payloads concurrently without acquiring the exclusive installation lock, while corrupt existing caches MUST fail explicitly without destructive repair.
- **AND** Exact-version verification of a managed cached engine happens once, at install time, before a freshly extracted cache is activated; a warm open does not re-probe it. An explicitly configured `dolt_binary` is not a managed cache and remains version-probed on every open.
- **AND** This is a deliberate trade: a cached executable whose bytes match the pinned digest yet cannot run, or reports another version, is no longer detected by a warm open itself and surfaces instead when the database server fails to start; the install-time probe and the Dolt-version-keyed cache directory are the mitigations.
- **AND** Missing-cache installation and publication MUST remain serialized, including an under-lock destination recheck.
- **AND** An explicit observed open MAY report only fixed, bounded stage values for actual startup work, including a project-ownership wait only while another process holds that ownership, creation of a project store that has no active memory, a schema upgrade of an existing active store, and a client's start of its own memory service; it MUST leave ordinary library opens silent, and an open run by the memory service itself MUST stay silent to its caller and MAY publish its stages only as the owner's activity record, must not weaken any payload digest or the install-time exact-version probe, and MUST report ready only after final store validation and activation succeed.

#### Scenario: First memory use
- **WHEN** memory is opened without an extracted runtime
- **THEN** Kuru extracts its bundled matching verified pinned engine under the installation lock and opens a private project database without network access.

#### Scenario: Offline cache
- **WHEN** offline memory access uses a valid cached runtime
- **THEN** memory opens using the fully digested cache, whose exact version was proven when it was installed, without waiting for an unrelated installer lock; an absent cache is initialized from bundled bytes, while an invalid existing cache gives a clear error.

#### Scenario: Observed startup
- **WHEN** an application requests an observed memory open
- **THEN** it receives fixed stages only where a contended project-ownership wait, managed cache verification or extraction, version probing of a freshly extracted engine or an explicit `dolt_binary`, database preparation, creation of a project with no active store, schema upgrade of an existing store, the client's start of its own memory service, or opening actually begins, and receives ready only with a usable returned store.

#### Scenario: Uncontended ownership
- **WHEN** an observed open acquires project ownership on its first attempt
- **THEN** it reports no project-ownership wait stage.

#### Scenario: Read-only open of a missing project
- **WHEN** a read-only open finds a project with no active store
- **THEN** it fails without reporting creation, and a read-only open of an older store fails without reporting an upgrade.

### Requirement: Owned private server lifecycle

Kuru MUST authenticate loopback SQL from first readiness, isolate runtime config, verify store identity, bound waits and retain ownership until its child is reaped.

#### Scenario: Own the private SQL process
- **WHEN** the memory backend starts, connects to or stops its database server
- **THEN** The per-project memory service SHALL own the writable server lifetime independently of any conversation client. Service exit or crash SHALL release its server through the existing lifetime supervisor; one client's exit or crash SHALL NOT release the server while another client or accepted operation remains.
- **AND** Unowned ports, PIDs and held locks MUST NOT authorize destructive takeover. Writable client opens SHALL attach to the validated service and MUST NOT independently start a second writer server. Inspection MAY attach without ownership. Directory activation and recovery MUST retain the lifecycle lease through any move and revalidate directory and lock identity.

#### Scenario: Writer crash
- **WHEN** a conversation client is killed without cleanup
- **THEN** the service removes that client's attachment and continues to own its Dolt child for other clients

#### Scenario: Service crash
- **WHEN** the service itself is killed without cleanup
- **THEN** its supervisor observes lifetime EOF and reaps the owned Dolt child before another service opens the store

#### Scenario: Wrong endpoint
- **WHEN** readiness encounters wrong credentials, datadir or project identity
- **THEN** opening fails without adopting or terminating a foreign process

#### Scenario: Inspection owns the server
- **WHEN** a writable client opens while a cold inspection owns the server
- **THEN** it waits for ownership or fails within its startup deadline; inspection cleanup cannot stop a server borrowed by the writer

#### Scenario: Interrupted initializer is still running
- **WHEN** recovery finds an otherwise valid stage with an active lifecycle owner
- **THEN** it waits or fails without moving the directory until the owner has reaped its child

### Requirement: Isolated durable revisioned memory

Memory SHALL preserve byte-sensitive namespace/key identity, message order, opaque JSON values and existing validation.

#### Scenario: Write revisioned project data
- **WHEN** a memory operation reads or changes an actor's persistent state
- **THEN** Mutations SHALL be atomic versioned batches with operation identity for uncertain-response reconciliation. Views MUST remain pinned to their branch, and candidate promotion MUST require its exact proven effective live base and target.
- **AND** Internal reconciliation MAY merge newer live into a clean private candidate before promotion; it MUST NOT merge candidate changes directly into live or relax exact fast-forward proof. A writable app may record one project-scoped first-run notice version only after the notice has been successfully presented; that state records presentation, not reading or consent.
- **AND** Missing or lower versions are pending, current or higher integer versions are settled, and malformed values MUST fail without a new mutation. Memory and conversation history SHALL NOT expire automatically.

#### Scenario: Transaction failure
- **WHEN** a batch fails after one row change
- **THEN** no partial batch is visible and prior history remains readable.

#### Scenario: Lost acknowledgement
- **WHEN** a committed operation loses its response
- **THEN** reconciliation identifies its committed result without duplicating the mutation.

#### Scenario: Candidate divergence
- **WHEN** live memory changes after a candidate captures its base
- **THEN** promotion against the old base fails without overwriting either history; only a separately proven private reconciliation may yield a new exact effective base and target for checked fast-forward

#### Scenario: First-run presentation is durable
- **WHEN** a writable project successfully presents the pending notice
- **THEN** one ordinary committed state revision records its version and a reopened store does not present that version again.

#### Scenario: Presentation fails
- **WHEN** stderr output or the first completed TUI draw fails before the notice is visible
- **THEN** the notice version remains pending and no provider or peer history receives notice text.

### Requirement: Preserved SQLite migration

Migration MUST validate the legacy store, preserve its original and a consistent snapshot including committed WAL data, and activate only a validated committed Dolt import.

#### Scenario: Migrate an older SQLite store
- **WHEN** the importer encounters legacy database content
- **THEN** It SHALL preserve current-project rows, ordering and JSON exactly; other projects SHALL remain recoverable from the preserved source. Interrupted imports SHALL be recoverable without duplicate activation or source modification.
- **AND** When any Unix data directory is rejected as non-owner-private, Kuru MUST give an actionable mode-0700 remedy naming that directory only if it is a real directory owned by the current user with group or other permission bits; the remedy applies with or without legacy SQLite.
- **AND** Kuru MUST NOT silently change permissions or advise that remedy for a link or foreign-owned path. Windows guidance MUST use the native owner privacy contract rather than a Unix mode command.

#### Scenario: Existing conversations
- **WHEN** an existing project first opens with Dolt
- **THEN** sessions, preferences, topology, private histories and relationship memories remain available in the same order.

#### Scenario: Failed import
- **WHEN** validation or activation is interrupted
- **THEN** the original remains usable and no partial target becomes the active memory store.

#### Scenario: Unsafe legacy directory
- **WHEN** a legacy SQLite open rejects a real current-user-owned Unix data directory whose mode grants group or other permissions
- **THEN** Kuru refuses before provisioning or import, identifies the exact directory and mode-0700 remedy, and leaves its mode and contents unchanged.

#### Scenario: Unsafe ordinary directory
- **WHEN** an ordinary open rejects a real current-user-owned Unix data directory whose mode grants group or other permissions
- **THEN** Kuru refuses before provisioning, identifies the exact directory and mode-0700 remedy, and leaves its mode and contents unchanged.

#### Scenario: Unsafe unowned or linked directory
- **WHEN** a Unix data path is a link or is not owned by the current user
- **THEN** Kuru refuses without suggesting that changing mode alone would make the path trusted.

### Requirement: Memory inspection

Kuru SHALL expose project memory status and revision history, and provider-free selected-mode notes for one resolved part or relationship identity. Each current note row MUST retain its stored signed sequence and role. Explicit selected-note forget MUST resolve the same identity and exact active notes location and remove only that row by namespace and sequence through an atomic versioned mutation.

#### Scenario: Selected current note is forgotten
- **WHEN** a user requests an existing selected identity's stored note sequence
- **THEN** the active notes location omits only that row after one committed mutation and the result discloses retained history

#### Scenario: Unknown or non-note sequence is rejected
- **WHEN** a user requests a missing sequence or an identity whose current notes namespace does not contain it
- **THEN** Kuru reports the exact request failure without deleting a transcript, another identity's note, or any other current note

#### Scenario: Revision inspection
- **WHEN** the user requests memory history after a committed update
- **THEN** the command reports the durable revision without exposing credentials or unrelated projects.

#### Scenario: Preserve history and disclose scope

- **WHEN** an explicit forget is requested
- **THEN** Kuru refuses an absent store before legacy import or state creation, preserves unrelated notes, conversations, identities and prior Dolt revisions, and discloses that forgetting does not erase historical revisions or other related text.
- **AND** Kuru SHALL document managed runtime configuration, migration, offline use and stopped-store backup and recovery.

### Requirement: Ordered compatible schema evolution

Kuru SHALL retain an immutable contiguous registry of released Dolt schema
migrations and SHALL apply every missing migration in order before returning a
writable current-schema store.

#### Scenario: Check the store schema
- **WHEN** the memory layer compares a stored version to the supported schema sequence
- **THEN** Committed `kuru_schema.version`, the compiled
  migration definitions and one immutable receipt per completed version SHALL be
  validated together. A version-1 source MUST NOT already contain the reserved
  migration receipt table. Schema version SHALL remain distinct from filesystem
  activation, server identity and supervisor protocol formats.
- **AND** Read-only opens
  MUST NOT migrate, and unknown future versions, gaps, changed definitions or
  mismatched receipts MUST fail closed without schema, ref or working-set
  mutation.
- **AND** Current-schema read-only inspection SHALL retain version-specific
  schema and receipt validation and bounded historical-attempt checks, reject any
  working change to either `kuru_schema` or `kuru_migrations` at every supported
  version, and permit unrelated dirty data or DDL without modifying it.

#### Scenario: Persisted old schema opens writable

- **WHEN** a valid committed version-1 project is opened by a binary whose current schema is version 2
- **THEN** Kuru publishes exactly one validated version-2 migration commit and receipt before returning the store, and a second open adds no migration commit.

#### Scenario: Old schema opens read-only

- **WHEN** a read-only open finds a supported schema below the current version
- **THEN** it reports the found and required versions without creating a branch, receipt, marker or working-set change.

#### Scenario: Unsupported or inconsistent schema

- **WHEN** the stable version row is newer than the binary, skips a supported transition, or disagrees with a compiled receipt or postcondition
- **THEN** opening fails before further mutation and preserves the store for inspection.

#### Scenario: Read-only working data and authority

- **WHEN** an attached or stopped current-schema store contains ordinary dirty data or unrelated DDL, or instead contains a change to either schema-authority table or malformed reserved migration refs
- **THEN** ordinary working data remains inspectable, authority/ref inconsistencies are rejected, and both outcomes preserve the exact head, ref inventory and full working status without migration or publication.

### Requirement: Isolated schema construction and publication

Each migration step MUST create or recover a strictly named migration branch at
the exact clean active-main base.

#### Scenario: Build a new schema generation
- **WHEN** a migration prepares and validates a database before publication
- **THEN** DDL, bounded data transformation, version
  advance and receipt SHALL form one clean validated Dolt commit whose direct
  parent is that base. Active `main` MUST remain at the complete prior version
  until an exact-base, fast-forward-only publication succeeds.
- **AND** An acknowledged or
  uncertain publication SHALL be accepted only after the original SQL session is
  absent and independent reconciliation observes clean main at exactly the base
  or validated target; every other result MUST fail closed without reset,
  deletion or another mutation.
- **AND** At and above the publication-record schema version, the same attempt commit
  that advances schema and writes the receipt also records that step's branch
  name, exact base, receipt operation and definition digest in the durable
  publication table, before the fast-forward publish; the record therefore
  reaches main in the same ref update as the schema and the receipt, never
  before and never separately.

#### Scenario: DDL session disappears before commit

- **WHEN** migration DDL leaves a dirty working root on its isolated branch and the accepted session ends before `DOLT_COMMIT`
- **THEN** active main remains clean at its prior head and version, the dirty attempt remains reachable unchanged, and a fresh exact-base attempt may be constructed.

#### Scenario: Branch creation reply is lost

- **WHEN** the reply to creating a reserved exact-base migration branch is lost
- **THEN** Kuru reconciles the exact branch name and head before either reusing it or failing, without creating an ambiguous second owner.

#### Scenario: Completed attempt survives process loss

- **WHEN** startup discovers one clean unpublished migration branch with the exact base, target schema, receipt and postconditions
- **THEN** Kuru reuses that target for checked publication without replaying its DDL or adding another migration commit.

#### Scenario: Retained attempts outlive their migration step

- **WHEN** main already contains a migration receipt and later conversation commits while clean completed or recognized dirty failed branches for that applied step remain
- **THEN** Kuru accepts a clean completed branch that main's committed publication record names for that step, without opening a connection to the branch or its commits, when the branch has no uncommitted changes, its head's sole parent is the recorded base, head and base are both in main's history, and the head carries that step's schema version and the receipt operation named by the branch, the record and main; it classifies every other retained branch as historical from its committed receipt, registered step and ancestry, requiring a clean completed branch's sole parent to validate as that step's source schema; a recorded branch that fails any of these checks fails the open without mutation; a record whose branch no longer exists is accepted while its recorded base remains in main's history; every branch remains unchanged, and Kuru continues opening or evaluating the next ordered step.

#### Scenario: Publication record rides the attempt commit

- **WHEN** a main-chain step at or after the publication-record version builds its attempt
- **THEN** the step, branch, exact base, receipt operation and definition digest are recorded in the same clean commit as its receipt, checked with the attempt before publication, and reach main only through the same exact-base fast-forward; the step that introduces records also records every earlier published branch it has just classified.

#### Scenario: Fast-forward reply is lost

- **WHEN** the real fast-forward has durably installed the validated target but its reply is lost
- **THEN** Kuru waits for the original session to end, recognizes the exact target once, and does not replay migration or publication.

#### Scenario: Attempt inventory is ambiguous

- **WHEN** reserved attempt names are malformed or excessive, multiple publishable targets exist, or an attempt has an unexpected head, receipt, ancestry or dirty shape
- **THEN** migration fails without changing main or deleting, resetting or merging any attempt.

#### Scenario: Publication record disagrees with main's history

- **WHEN** a retained branch's publication record names a base or head that is not in main's history, names a head whose sole parent is not the recorded base, names a branch with uncommitted changes, names a receipt operation that disagrees with the branch name or main's receipt, names a definition digest or record format other than the compiled one, or names a head whose `AS OF` read does not carry the recorded schema version and receipt operation
- **THEN** opening fails closed with the disagreement reported, without mutating the branch, the record or main, and without falling back to full classification of that branch.

#### Scenario: Store predates publication records

- **WHEN** a writable open finds a supported store without publication records
- **THEN** Kuru classifies its retained branches in full one last time, applies the record step through the ordinary migration path, and uses the records on later opens; a read-only open requires that writable upgrade first.

### Requirement: Owned migration lifecycle

Before `DOLT_BRANCH` or any other migration mutation, Kuru MUST transfer the
checked project startup lock, owned server, current main pool, plan and expected
base to one accepted migration worker.

#### Scenario: Acquire a migration lease
- **WHEN** Kuru opens a project that needs a schema transition
- **THEN** Caller cancellation SHALL NOT abandon
  accepted work. The worker MUST own branch creation, mutation connections,
  session teardown, outcome reconciliation, validation, pool closure and server
  reaping, and MUST retain the startup lock through that boundary. It SHALL NOT
  publish a `MemoryStore` to an abandoned caller.
- **AND** After process loss, the
  supervisor lifecycle and the next cold open SHALL establish owner/session
  absence before classifying durable attempts.
- **AND** The startup lock MUST enter the owned server-startup path before any child
  spawn or asynchronous startup suspension, so cancellation during server startup
  retains the same authority through actual reaping.

#### Scenario: Server startup is cancelled

- **WHEN** a store opener is cancelled after its owned supervisor launches but before server startup returns
- **THEN** the retained startup lock follows the independent reaper and a competing opener cannot acquire writer authority while that supervisor still owns Dolt.

#### Scenario: Open is cancelled after acceptance

- **WHEN** the caller cancels after the worker accepts migration but before publication completes
- **THEN** the worker completes or reconciles the attempt, closes and reaps Dolt while retaining the startup lock, and no later opener observes an active session or intermediate main.

#### Scenario: Process exits during migration

- **WHEN** the migration process exits after creating or committing an attempt
- **THEN** the supervisor reaps the owned server before a later writer starts, and the later open classifies preserved branch state before further mutation.

#### Scenario: Existing inspection server owns the lifecycle

- **WHEN** a writable old-schema open encounters a live server owned for inspection
- **THEN** it waits or fails within the existing startup deadline without attaching as a writer, taking over the owner or beginning migration.

### Requirement: Current-schema staging and preserved failures

Fresh and legacy-import stores SHALL reach the same current schema and receipt
chain in their unpublished private staging directory before `ready.json` is
published.

#### Scenario: Stage data for the current schema
- **WHEN** a migration creates a destination or recovers from a failed attempt
- **THEN** A failed or interrupted stage MUST remain unactivated, be stopped
  before movement, and be preserved under the checked interrupted-stage protocol
  with its identity, refs, working sets and imported history intact. Recovery
  MUST NOT synthesize an activation record from SQL state, reuse a dirty stage or
  move a live directory.
- **AND** Existing format-1 activation identity and original
  legacy source/snapshot SHALL remain unchanged.
- **AND** A staging directory MAY instead reach the current schema through an adopted
  copy of a machine's store template rather than the migration chain.
- **AND** Recovery
  MUST classify such a stage before any class that would start an engine, and
  MUST NOT start an engine on one: a copy interrupted before its identity marker
  was written, and a copy whose identity marker is present but which never
  published `ready.json`, whatever point its adoption reached, are both
  preserved under the interrupted-stage protocol without a server ever starting
  against them.
- **AND** A template copy that published `ready.json` is recovered as any
  ready stage is. A stage without an identity record holding anything outside
  the copy remnant's allowed set remains unrecognized and fails before any
  engine start.

#### Scenario: Fresh or imported activation

- **WHEN** a new Dolt store is initialized directly or from a preserved SQLite snapshot
- **THEN** its owned live staging session validates the complete current schema and ordered receipts, publishes the existing activation record, and then stops and reaps the server before directory publication.

#### Scenario: Staged migration is interrupted

- **WHEN** migration fails before a staging store publishes `ready.json`
- **THEN** Kuru reaps its server and preserves the whole unactivated stage before constructing another, without modifying the source import or active project directory.

#### Scenario: Previous binary left a ready stage

- **WHEN** recovery finds an already-ready stage with a supported older schema, clean captured revision, valid receipt chain and only valid historical attempts through its recorded schema
- **THEN** it activates that accepted stage under the retained locks without changing its marker, then applies missing migrations through the ordinary active-main path; a newer-step attempt, dirty state or unknown schema fails before activation.

#### Scenario: Copy remnant is preserved without starting an engine

- **WHEN** recovery finds a staging directory with no `identity.json`, a `data/` directory, and no top-level entry outside the allowed set of `data/`, a `staging/` directory holding only temporary record files, and a Unix `lifecycle.lock`
- **THEN** Kuru waits for quiescence within the existing bound and preserves the whole stage under the interrupted-stage protocol without starting an engine against it.

#### Scenario: Unready template copy is preserved without starting an engine

- **WHEN** recovery finds a staging directory whose `identity.json` names a source template and no `ready.json` exists, whatever point the prior adoption attempt reached
- **THEN** Kuru waits for quiescence within the existing bound and preserves the whole stage under the interrupted-stage protocol without starting an engine against it, and never runs adoption SQL as part of recovery.

#### Scenario: Ready template copy is reused

- **WHEN** recovery finds a template copy that completed adoption, validation and its template shape check and published `ready.json`
- **THEN** it is inspected and activated through the existing ready-stage path at its recorded initial revision, without adoption running again.

### Requirement: Version-aware historical branch preservation

Schema migration MUST leave every prior main revision and every existing
candidate name, head, row and branch-local schema unchanged.

#### Scenario: Open historical state
- **WHEN** an older branch or revision is encountered after a schema change
- **THEN** Internal
  historical inspection SHALL read the stable branch schema version first and
  select the retained validator and reader for that version without migrating the
  branch or applying latest-schema validation. A pre-migration candidate SHALL
  remain stale against migrated main and MUST NOT overwrite later history.
- **AND** Historical inspection SHALL reject working changes to either `kuru_schema` or
  `kuru_migrations` at every supported version while permitting unrelated dirty
  data or DDL. It SHALL retain version-specific schema and receipt validation and
  leave the inspected branch unchanged.

#### Scenario: Old candidate after main upgrade

- **WHEN** main upgrades from version 1 to version 2 while a candidate contains committed version-1-only history
- **THEN** the version-1 reader returns that history unchanged, the candidate ref is unchanged, promotion is refused as stale, and a new version-2 candidate can still promote.

#### Scenario: Later migration follows retained history

- **WHEN** main has later writes after version 2 and the binary adds the registered version-2-to-version-3 step while retained version-2 attempt branches still exist
- **THEN** Kuru recognizes the older attempts as historical, constructs version 3 from the exact current main head, and preserves every earlier ref and row.

#### Scenario: Historical dirty data does not hide dirty authority

- **WHEN** a supported historical branch has unrelated dirty data or DDL, or a malformed committed version-1 receipt table is hidden by a dirty drop
- **THEN** valid ordinary history remains readable, the dirty authority is rejected even when the live receipt table is absent, and the branch head, refs and full working status remain unchanged.

#### Scenario: Historical branch has a future schema

- **WHEN** internal inspection encounters a branch version unknown to the binary
- **THEN** it refuses that branch without routing it through a current-store reader or modifying any ref.

### Requirement: Revision-pinned active memory export

Kuru SHALL export all `messages` and `state` rows read-only, without a provider, at one supported committed `main` revision. Preserve message content and state outside declared exclusions. Exclude dirty work, candidates, prior revisions, operational or authority tables and native continuations with linked provider IDs. Count excluded continuations. Unsupported schema, invalid identifier or JSON, cursor mismatch, query failure or count mismatch MUST fail export.

#### Scenario: Captured main stays coherent while it advances
- **WHEN** an export captures active `main`, a writer then advances `main`, and
  an unpromoted candidate or dirty working state exists
- **THEN** every export page and count comes from the captured committed hash,
  with no later, candidate, or dirty record included

#### Scenario: Signed and unknown application records survive pages
- **WHEN** stored messages include signed sequence boundaries and unknown
  namespaces while state includes unknown JSON fields and keys across page edges
- **THEN** each `messages` and `state` row appears exactly once in stable order
  with its unchanged storage identity and payload outside the native exclusion

#### Scenario: Export reader cannot cross snapshots
- **WHEN** an application reuses a page cursor with another captured snapshot
  or a later page/schema read fails
- **THEN** the read fails before a successful complete export is reported

#### Scenario: Checked export reader

- **WHEN** Kuru opens an active export
- **THEN** it rejects candidate views, captures the active revision once and retains a validated commit-qualified pool resolving to that exact revision through all pages
- **AND** it never drops an application record or dumps an internal table dynamically

#### Scenario: Paged payload and exclusion accounting

- **WHEN** the reader emits application records
- **THEN** it pages messages in signed sequence order and state in binary key order, uses a distinct first-page cursor and releases SQL connections between bounded queries
- **AND** it retains each signed message sequence, exact UTF-8 namespace, role, content, exact state key and parsed JSON value outside the linked-ID exclusion
- **AND** it verifies final emitted counts against the committed counts and reports the number of excluded private continuations without reading their payloads into export

### Requirement: Atomic durable turn checkpoints

Each admitted turn SHALL retain a versioned application-state journal value
containing its original bounded ID, exact request identity, ordered lifecycle
transitions, possible-dispatch state, and any authoritative completed
`TurnOutput`.

#### Scenario: Persist a turn boundary
- **WHEN** Kuru records a turn checkpoint and its associated messages
- **THEN** A new local CLI/TUI submission MUST atomically write the started
  journal state, exactly one early user transcript row and the session-scoped
  single last-submission tuple. Completion MUST atomically write the ended journal
  state, exactly one assistant transcript row, and the matching session, topology,
  and session-index values.
- **AND** Interrupted turns MUST atomically retain their user
  transcript and journal history with exactly one fixed interruption transcript
  marker and no fabricated assistant message. A completed-answer reconciliation
  MUST add no marker. These records SHALL use the existing message and opaque state
  schema and remain ordinary durable user content.
- **AND** Turn-journal rows SHALL be durable no-expiry safety and idempotency history. Their aggregate storage grows in proportion to admitted turns; completed result
  data remains retained for indefinite exact retry even though the response event
  does not duplicate the answer body.
- **AND** Kuru MUST NOT cap, expire, fold into
  transcript metadata, rewrite or automatically delete these rows.

#### Scenario: Interrupted admitted prompt
- **WHEN** a turn is cancelled or fails after its admission checkpoint and before completion
- **THEN** its user prompt, one interruption marker and started/interrupted journal history remain durable with no assistant transcript row.

#### Scenario: Atomic completed answer
- **WHEN** completion is accepted or its acknowledgement is lost
- **THEN** reconciliation observes either the complete assistant/session/journal checkpoint or its complete absence, without a marker, partial checkpoint or duplicate transcript row.

#### Scenario: Safe pre-dispatch resume
- **WHEN** a matching started or interrupted ID has no possible-dispatch marker
- **THEN** the harness may resume it without appending the existing user transcript or replacing the last-submission tuple.

#### Scenario: Retained completed history
- **WHEN** many turns complete and later exact retries are requested
- **THEN** each session-scoped journal row and completed output remains available without expiry or aggregate-cap deletion.

### Requirement: Dispatch uncertainty precedes actor work

The journal possible-dispatch marker MUST become durable before work is sent to an actor mailbox or any provider, tool, cognitive, or A2A operation can begin. Recovery MUST treat the marker conservatively and MUST NOT claim whether a particular external call occurred.

#### Scenario: Loss around actor admission
- **WHEN** cancellation or process loss occurs after possible-dispatch persistence but before or during actor work
- **THEN** recovery surfaces an incomplete possibly dispatched turn and does not duplicate private actor history or external effects through automatic replay.

### Requirement: Bounded operational storage maintenance

For historical schema versions 1 through 3, after reconciling a prior uncertain mutation each branch SHALL retain only the current mutation receipt in active state and MUST replace it in the same transaction as the next mutation.

#### Scenario: Maintain operational records
- **WHEN** the store evaluates data for maintenance or retention
- **THEN** For the upgraded current writable schema, each accepted mutation SHALL retain compact indexed request-bound receipt evidence in the existing operations table; a later mutation MUST NOT erase that evidence. Historical validators MUST continue to read old branches according to their committed schema, and old candidate branches MUST remain unchanged.
- **AND** Candidate branches MUST be reclaimed only after an explicit promotion or abandonment is durably represented by an exact Kuru-owned branch-ref transition, all accepted candidate writes have settled, and every relevant SQL session has ended. Age, process IDs, handle drops, broad name-prefix matches and old unrecorded branches MUST NOT authorize candidate deletion.
- **AND** Startup MUST NOT finish a merely requested promotion; it MAY reclaim a promoting candidate only when its exact head is already reachable from live history and MUST otherwise preserve it for explicit resolution.
- **AND** Known dirty, mismatched or unresolved candidate refs that require no startup mutation MUST NOT prevent ordinary main use; changing or ambiguous identities, database observation failures and unsettled SQL sessions MUST still stop startup.
- **AND** The owned server SHALL enable the pinned engine's bounded, growth-triggered automatic garbage collection and retain its diagnostics. GC MUST run inside the owned Dolt lifecycle, MUST preserve every referenced live, candidate, historical and export view, and MUST NOT be described as expiry or secure erasure.

#### Scenario: Current-schema receipts survive later writes
- **WHEN** repeated managed mutations commit on one current writable branch, including one whose acknowledgement is lost
- **THEN** each matching compact receipt remains indexed and queryable after later writes, so the lost result can be reconciled without duplicating its effect.

#### Scenario: Current receipt replaces reconciled receipt
- **WHEN** repeated mutations commit on a historical schema-1-through-3 branch, including one whose acknowledgement is lost
- **THEN** the lost result is reconciled before the next mutation, which atomically replaces the prior receipt while preserving both committed revisions; upgraded writable branches retain indexed receipts instead.

#### Scenario: Historical receipt remains historical
- **WHEN** an old branch retains its schema-1-through-3 sole receipt while current main uses the retained format
- **THEN** its old validator reads that branch without migration or a fabricated request fingerprint, and no old candidate is promoted across the changed live base.

#### Scenario: Candidate transition is partially observed
- **WHEN** process loss or a dropped reply leaves both an ordinary candidate ref and its exact status ref
- **THEN** Kuru compares both exact names and heads after SQL-session teardown, preserves every mismatched or uncertain state, and removes an exact duplicate only while retaining the durable status ref.

#### Scenario: Promotion was requested before process loss
- **WHEN** startup finds a valid promoting ref whose head has not reached live history
- **THEN** startup preserves the candidate without merging it or inferring abandonment.

#### Scenario: Preserved candidate is ineligible for cleanup
- **WHEN** startup finds a strict status identity whose dirty or mismatched state cannot be reclaimed without risking private history
- **THEN** it preserves every ref and permits ordinary main use only after proving that no candidate mutation or SQL session remains unsettled.

#### Scenario: Candidate is explicitly resolved
- **WHEN** promotion has made the candidate head reachable from live history or settled runtime failure explicitly abandons the candidate
- **THEN** Kuru reclaims only the exact resolved ref under owned no-live-view authority, while promoted main history and unrelated unresolved candidates remain readable.

#### Scenario: Pinned engine performs garbage collection
- **WHEN** the configured growth threshold schedules GC or an actual-engine fixture invokes the same pinned collector
- **THEN** one engine-owned collection uses session-aware safepoints, preserves referenced revisions and usable connections, and ends when the owned server is reaped.

### Requirement: Explicit managed-project purge

Kuru SHALL expose an explicitly confirmed, canonical-project-scoped purge that
removes the verified managed Dolt store and all of its managed revision history.

#### Scenario: Remove one project's managed data
- **WHEN** a person explicitly requests a managed memory purge
- **THEN** It MUST acquire and verify the command writer/startup/lifecycle authority before
  publishing any destructive intent, MUST NOT provision an engine, import legacy
  SQLite, construct a provider, or kill another owner, and MUST retain stable lock
  objects.
- **AND** One checked control record MUST retain legacy-import suppression and any
  incomplete original/quarantine identity inventory until removal is verified. An
  ordinary open MUST reject incomplete purge authority; after completed purge it MAY
  create an empty fresh store but MUST NOT automatically import the suppressed
  project from legacy SQLite.

#### Scenario: Confirmed project purge
- **WHEN** the user confirms purge for a quiescent managed project
- **THEN** Kuru removes only that project's verified active and retained managed
  recovery trees, verifies their absence, and records completed legacy-import
  suppression without altering another project, shared legacy source, export,
  engine cache, or stable lock.

#### Scenario: Live owner or interrupted removal
- **WHEN** lifecycle authority cannot be acquired or removal is interrupted
- **THEN** no unverified path is removed, a live-owner refusal leaves no new
  purge record, and a retry uses the recorded identities rather than a
  replacement occupying an original pathname.

#### Scenario: Legacy reopen after purge
- **WHEN** a project with importable legacy SQLite is purged and later opened
- **THEN** the project opens as a fresh empty managed store without resurrecting
  the suppressed project's legacy rows while other project imports remain
  available.

### Requirement: Discriminated typed message persistence

Memory SHALL distinguish legacy text rows from typed block payloads using an
explicit durable content-format discriminator introduced by an ordered migration.

#### Scenario: Round-trip a message through storage
- **WHEN** Kuru writes or reads a message containing typed content
- **THEN** Legacy content bytes, sequence, namespace, role, revisions and retained candidates
  MUST remain intact. Readers MUST select the codec and available columns according
  to the viewed schema, including supported historical and candidate schemas. An
  unknown format or malformed typed payload MUST fail explicitly without a text
  fallback.
- **AND** Typed writes to an old-schema view MUST be refused, while supported
  legacy text operations remain compatible. Typed message checkpoint publication
  and journal/state publication MUST remain one reconciled operation.

#### Scenario: Upgrade with JSON-looking legacy content

- **WHEN** a released old-schema store containing JSON-looking message strings upgrades and reopens
- **THEN** each old row remains exact text, new typed rows round trip as blocks, and retained old-schema revisions/candidates remain readable.

#### Scenario: Interrupted publication

- **WHEN** typed checkpoint publication has an uncertain reply or caller cancellation
- **THEN** existing receipt reconciliation determines its outcome without duplicate messages or a split message/state commit.

#### Scenario: Unsupported stored format

- **WHEN** a reader encounters an unknown content format or malformed typed payload
- **THEN** it reports a bounded storage error rather than partial or silently flattened history.

### Requirement: Typed export and legacy import compatibility

Revision-pinned exports SHALL carry the message content-format discriminator and
exact stored content, with an explicit export-format version that prevents typed
JSON being mistaken for legacy text. Markdown SHALL describe structured blocks
truthfully. Legacy SQLite import MUST retain source bytes and import messages as
legacy text; this change MUST NOT infer typed semantics from string contents or
change explicit forgetting, purge or no-expiry guarantees.

#### Scenario: Mixed-format export

- **WHEN** a committed store containing legacy text and typed messages is exported as JSON or Markdown
- **THEN** content, format, provenance and counts are preserved, and structured content is distinguishable from literal legacy prose.

#### Scenario: Read-only legacy import

- **WHEN** an existing supported SQLite fixture is imported into the new schema
- **THEN** source bytes remain unchanged and imported strings retain their original text interpretation.

### Requirement: Session provenance schema preservation

The current Dolt schema SHALL retain nullable session provenance on raw message rows and strict context-summary records and cursors. Migration, candidates, full-memory export and recovery MUST preserve the exact optional session identity, global sequence, summary provenance and cursor state; they MUST NOT derive a session from a namespace, current process or most recent conversation.

#### Scenario: Current schema upgrade preserves unattributed history
- **WHEN** a released schema store containing typed and legacy private rows upgrades
- **THEN** existing rows retain their exact sequences and payloads with null session identity, new attributed rows validate against the current schema, and historical candidate views continue to use their committed schema.

#### Scenario: Full-memory export
- **WHEN** an owner exports a committed revision containing attributed rows, unattributed rows, summaries and cursors
- **THEN** every optional session identity and provenance coordinate is represented exactly without moving a legacy row into session continuity.

### Requirement: Bounded session cursor history projection

Memory SHALL expose a read-only newest-history suffix for one exact namespace and session strictly after an exclusive durable sequence.

#### Scenario: Read a session history window
- **WHEN** an actor requests a bounded range of messages after a cursor
- **THEN** One checked result MUST carry the pinned live or candidate view, captured revision, requested cursor, exact count of all eligible rows and the newest complete sequenced rows that fit the requested limit and shared session-source byte bound.
- **AND** The result MUST preserve ascending durable order, MUST exclude rows at or before the cursor and rows from every other namespace, session or unattributed legacy history, and MUST behave identically through local and managed views without paging, export access or mutation authority.

#### Scenario: More eligible rows than one source page

- **WHEN** one session has more than 1,024 raw rows after its summary cursor and sibling namespaces and sessions have interleaved global sequences
- **THEN** a bounded request returns only that session's newest requested sequenced suffix in ascending order and reports the exact count of all eligible rows.

#### Scenario: Exact cursor has no later rows

- **WHEN** the cursor equals the newest eligible sequence or a zero-limit count is requested
- **THEN** the projection returns no rows, retains the exact view, revision and cursor, and reports the exact eligible-row count without treating omitted rows as absent.

#### Scenario: Candidate history stays isolated

- **WHEN** a candidate appends session rows after its captured base while live memory advances independently
- **THEN** the candidate projection returns only its pinned candidate suffix and revision while the live projection excludes unpromoted candidate rows.

### Requirement: Truthful versioned context provenance

The main memory schema MUST advance through a forward v6 migration that allows a context summary and its private reasoning records to carry exactly one real provenance kind: a conversation turn or an internal operation.

#### Scenario: Determine the origin of context
- **WHEN** Kuru reconstructs context from a stored message or revision
- **THEN** An operation-attributed context record MUST identify its producing actor and invocation. Existing turn-attributed rows, serialized values, deterministic IDs and private state keys MUST retain their exact pre-v6 representation and identity, and the independently versioned usage registry MUST remain at v4.

#### Scenario: Existing turn records survive the forward migration

- **WHEN** a v5 store containing context summaries and private reasoning records is upgraded to v6
- **THEN** every historical row remains readable and exportable with its original turn attribution, serialized record format, deterministic ID and private state key, without an inferred operation or producer actor.

#### Scenario: Internal compaction records use operation provenance

- **WHEN** an accepted internal compaction checkpoints a context summary and private reasoning sidecar
- **THEN** the context record and every sidecar record carry the same real session, producer actor, invocation and operation, carry no fabricated turn, and use domain-separated operation identities.

### Requirement: Atomic context summary and private sidecar checkpoint

The memory owner MUST validate and publish an accepted context summary, its cursor advance and its bounded private reasoning sidecar in one revision-checked SQL transaction under one logical receipt. Any stale revision or cursor, invalid binding, identity conflict, cancellation before dispatch or rejected input MUST leave all three effects absent. An accepted reply loss MUST reconcile the whole checkpoint without redispatching provider work or publishing a prefix.

#### Scenario: Stale checkpoint has no side effects

- **WHEN** a checkpoint carries a stale source revision, moved cursor or source range that no longer matches its pinned view
- **THEN** the owner returns the typed definite stale result and writes no context summary, cursor or private reasoning key.

#### Scenario: Sidecar conflict has no prefix

- **WHEN** any operation-attributed sidecar key already exists with a different settled payload
- **THEN** the owner returns the typed definite reasoning-summary conflict and the transaction publishes none of the checkpoint, cursor or sidecar records.

#### Scenario: Accepted lost reply reconciles one atomic outcome

- **WHEN** the owner accepts and commits the combined checkpoint but the client loses its reply
- **THEN** the existing logical receipt proves the entire transaction committed, an exact retry is idempotent, and no second provider invocation or partial sidecar write occurs.

### Requirement: Combined checkpoint request bounds

The facade MUST validate the complete serialized checkpoint envelope before selecting or acquiring a local or remote mutating backend, and the owner MUST repeat the same validation before mutation. The complete typed payload MUST be limited to 64 MiB, remain below the managed 100 MiB frame after fixed RPC wrapping and reject any one-byte excess; component limits alone MUST NOT authorize a larger combined request.

#### Scenario: Worst-case escaping fits the managed frame

- **WHEN** the maximum accepted record count and aggregate payload use JSON control characters with worst-case escaping
- **THEN** the complete serialized checkpoint request remains within 64 MiB and below the managed frame limit.

#### Scenario: Invalid or oversized request never attaches mutably

- **WHEN** a checkpoint violates provenance binding, record invariants, batch count or the complete serialized size by one byte
- **THEN** the facade returns a definite validation error before backend selection or mutating attachment, and owner-side direct callers receive the same no-effect refusal.

### Requirement: Template-born stage identity and adoption

A staging directory copied from a machine's store template SHALL carry an
optional `template` field in its activation identity record naming the
template it was copied from.

#### Scenario: Adopt a project from a template
- **WHEN** a fresh store is staged from a pre-migrated template
- **THEN** A template key is one portable path component of
  lowercase ASCII letters, digits, `_` and `-`, at most 128 bytes; an identity
  record naming any other key is invalid.
- **AND** A store that was not copied from a template
  SHALL serialize its identity record with no such field present, byte-for-byte
  as before this requirement existed, and the identity record format SHALL
  continue to reject an unrecognized field so that a binary predating this
  requirement fails closed on a template-born store's identity record instead of
  misreading it.

#### Scenario: Inspect a stage before adoption
- **WHEN** a stage from a template has no confirmed initialized identity
- **THEN** While a staging directory's identity record is not yet marked initialized and
  names a source template, Kuru MUST, before any other bootstrap mutation,
  compare the named template against the supervisor's own compiled template key
  and refuse to proceed if they differ, without treating that refusal as a
  judgement on the template's bytes.
- **AND** Once initialized, a template-born store's
  identity record MUST NOT be compared against any compiled key again, so that a
  store already adopted from a template continues to open under a later
  compiled key.

#### Scenario: Adopt the copied identity
- **WHEN** a verified copy is ready to acquire its own identity
- **THEN** Adoption from a verified template copy MUST happen at most once, only from a
  staging directory whose identity record is not yet marked initialized and
  names a source template, and MUST NOT be attempted again once that mark is
  set or from any recovery path.
- **AND** Adoption MUST verify that the placeholder
  instance and project-scope row the template publishes is present, unchanged
  and the only row, and that the working set is clean, on both the copy's usage
  branch and its main branch before rewriting either one, MUST rewrite that row
  to the copy's own new instance and project scope and commit the change on the
  usage branch and then on main, each as its own Dolt commit, and MUST verify
  the rewritten row on both branches before the identity record is marked
  initialized.
- **AND** A copy's credentials MUST be newly generated and MUST NOT be
  usable against any other copy of the same template or against the template
  itself.

#### Scenario: Validate a copy before readiness
- **WHEN** a staged copy starts its own database for the first time
- **THEN** Before a template copy publishes `ready.json`, its own engine MUST validate
  the store and check the template shape with the adopted identity: the exact
  branch set of `main`, the usage branch and one clean retained migration
  branch per executed schema step; both refs at their current schema versions
  with clean working sets; commit counts on both refs derived from the compiled
  migration registries plus one adoption commit each; the adopted identity as
  the only identity row on both refs; no rows in any project-data table; and no
  views, triggers, routines, stored schema objects, stored procedures or ignore
  rules.
- **AND** A branch or table list that holds more entries than the check reads is
  a verdict, never a silently truncated set. The same check, with the
  placeholder identity and no adoption commits, SHALL be the one a template
  build runs. A completed shape query that returns another value is a verdict
  against the template's bytes; a query error or deadline is not.
- **AND** The shape
  check classifies each retained `main` migration branch from `main`; retained
  usage-branch migration branches are only counted there, and are classified by
  the usage-branch validation that a template build runs and that every
  writable open runs when it establishes the usage ledger.
- **AND** The compiled usage
  registry retains no such branch while it ends at the schema a usage branch is
  anchored at; a usage schema step beyond it MUST first make the template build
  and a copy's first engine classify those branches before `ready.json`.

#### Scenario: Handle a failed adoption
- **WHEN** comparison or validation during adoption fails
- **THEN** A completed comparison that finds the row, the working set, the count of
  rows a rewrite affected, or the template shape to be something other than
  what adoption expects is a verdict against the template's bytes, and Kuru
  MUST report it through a response type distinct from an ordinary failure and
  from a client-side startup error, which the opening client MUST surface as
  the same typed verdict.
- **AND** An
  engine failure, a lost or malformed reply, a deadline, an authentication
  failure, a SQL error unrelated to the expected row or count, or a mismatched
  compiled template key MUST NOT be reported through that verdict response.
- **AND** A copy whose `kuru` database or usage branch is missing fails adoption with a
  SQL error, so it is an ordinary failure rather than a verdict; the template
  cache's structural check before any stage is copied, not adoption, MUST be
  what detects that corruption of a template.
- **AND** Every adoption failure, verdict or not, fails the copy's engine start. That
  failure, or a failure to open the started engine's main pool, stops and reaps
  the engine and leaves the unready stage in place, as a failed first staging
  start is left today, and the next open's recovery
  preserves it under the interrupted-stage protocol without starting an engine
  against it.
- **AND** A failure after the engine has started and adopted the copy
  (validation, the template shape check or publication of `ready.json`) is
  preserved by the staging job itself, as any failed validation of a stage is. In neither case is adoption retried.

#### Scenario: Compare independent copies
- **WHEN** two stores were created using the same machine and template key
- **THEN** Stores copied from the same machine's template for the same template key
  SHALL share that template's pre-adoption history with identical commit
  hashes: the schema-initialization commit, which holds only the fixed
  placeholder identity, and the schema migration commits and their retained
  branch heads.
- **AND** Those shared commits MUST contain only schema, migration
  receipts and the placeholder identity, never project data, another project's
  identity or any credential.
- **AND** Each copy's own history SHALL begin at its
  adoption commits on main and on the usage branch, which record its own
  instance and project scope, and its activation record's initial revision
  SHALL be that main adoption commit.

#### Scenario: Cold store identity record is unchanged

- **WHEN** a store is created directly or by legacy import, without any source template
- **THEN** its identity record serializes with no template field present, byte-identical to the record a store without this requirement would have produced.

#### Scenario: Adoption gives a copy its own identity

- **WHEN** two staging directories are independently copied from the same verified template and each completes adoption
- **THEN** each ends with a distinct instance identifier, distinct project scope, distinct credentials and its own initial revision, neither copy's reader credential is accepted by the other's server, and both copies' pre-adoption commit hashes are identical to each other and to the template's.

#### Scenario: A verdict against the template's bytes is typed and distinct

- **WHEN** the placeholder row adoption expects is not present unchanged on either branch, either working set is dirty, or a rewrite affects a count of rows other than the one expected
- **THEN** Kuru reports the distinct verdict response before either branch is rewritten where the comparison precedes the rewrites, the unready staging directory is left in place and preserved by the next open's recovery without an engine start, and adoption is never retried.

#### Scenario: A template shape violation prevents the ready marker

- **WHEN** an adopted copy holds an extra commit, an extra branch, a project-data row, a view or more tables than the check reads
- **THEN** its engine reports the typed verdict before `ready.json`, the staging job preserves the unready stage under the interrupted-stage protocol, and no active project directory appears.

#### Scenario: An engine failure during adoption is not a verdict

- **WHEN** adoption meets an engine crash, a lost commit reply, a bootstrap deadline, an authentication failure, a missing `kuru` database or usage branch, or a mismatch between the staging directory's named template and the supervisor's own compiled template key
- **THEN** Kuru reports an ordinary failure, not the distinct verdict response, the unready staging directory is left in place, and the next open's recovery preserves it under the interrupted-stage protocol without starting an engine against it.

#### Scenario: An initialized template-born store opens under a later compiled key

- **WHEN** a store already adopted from a template is opened by a supervisor whose compiled template key differs from the one the store's identity record names
- **THEN** the open proceeds without any key comparison or adoption attempt, because the comparison applies only while the store's identity record is not yet marked initialized.

### Requirement: Per-machine store template cache

A host that caches store templates MUST keep each published image private and independent of any one project.

#### Scenario: Manage templates in the engine cache
- **WHEN** a host stores or uses the template for a particular build and schema
- **THEN** A machine's engine cache MAY hold, under its current engine version
  directory, a private `templates/` area keyed by content: a permanent lock
  file per key, a published template directory per key holding only a manifest
  and a captured `data/` tree, and transient build, capture-stage and
  quarantine directories distinguished from a published template by name.
- **AND** A
  published template directory MUST hold only its manifest and `data/`, and its
  `data/` MUST hold only schema, migration receipts and a fixed placeholder
  identity: no `identity.json`, `config/`, `home/` or engine secret, so the same
  published template MAY be copied by every project that shares the cache, and
  an explicit project purge MUST NOT remove it.

#### Scenario: Identify the reusable image
- **WHEN** a process determines which published template it can use
- **THEN** The key naming a published template MUST be computed, once per process, from
  exactly the inputs that determine the bytes a fresh chain-built store would
  hold: a fixed format constant, the pinned engine version, the pinned engine
  executable's verified digest, the target triple, the current schema version,
  the current usage-schema version, the digest of every compiled migration and
  usage-migration registry definition in declared order, and the creation-time
  SQL statements, placeholder literals, commit-message formats and supervisor
  configuration behavior that shape an empty store's bytes.
- **AND** The key MUST NOT
  depend on the supervisor executable's own bytes or on any source file's
  digest, so an instrumented and an ordinary supervisor build interchangeable
  templates for the same key. A template built under one key MUST NOT be read,
  copied or treated as valid under a different key.

#### Scenario: Build under exclusive ownership
- **WHEN** the cache builds a fresh template for a key
- **THEN** A template MUST be built only under its key's own exclusive lock, by running
  the real schema-migration chain and the real usage-branch upgrade against a
  fixed placeholder identity on one engine, then validating that engine's
  active schema and the same shape assertion a copied stage validates after
  adoption, parameterized with the placeholder identity in place of an adopted
  one.
- **AND** That shape assertion MUST read every commit on the main branch and on the
  usage branch and compare each commit's committer, committer email, author,
  author email and message, and the history's length, with the history derived
  from the compiled registries: the engine's own first commit under its fixed
  system account, then commits under Kuru's fixed author with the
  initialization message, one upgrade message per executed step naming its
  retained attempt's operation, and the adoption message once adopted.
- **AND** A
  completed history read that differs is a verdict against the bytes. A build
  MUST refuse to publish, and MUST leave any previously published template for
  its key untouched, unless every one of those assertions passes.
- **AND** Before publication, the captured `data/` tree MUST be scanned for occurrences
  of the build directory's own absolute path, either engine secret used during
  the build, or the local host name, and publication MUST be refused if any
  occurrence is found.
- **AND** The scan finds literal occurrences only, because the
  engine stores its data compressed, and it MUST skip a host name shorter than
  four bytes, which occurs by chance in compressed storage and would refuse
  sound builds.
- **AND** The shape assertion above, which reads the database itself, is
  the guarantee that a template holds no project data, recorded host or user
  identity or credential; the byte scan is an additional precaution.
- **AND** Publication MUST be a rename that does not replace an
  existing published directory for the same key, verifying the moved
  directory's identity after the rename; on a publication failure the build's
  own verified, unpublished stage MAY still be copied by its own caller, and
  MUST be left in place for the next exclusive-lock holder to resolve.
- **AND** A holder
  of a key's exclusive lock that builds or quarantines MAY remove that same
  key's own abandoned build and capture-stage directories, without waiting for
  an engine that has not yet stopped: an entry whose engine lease is still held,
  or whose removal fails, MUST be left for a later holder.

#### Scenario: Copy a published template
- **WHEN** a caller tries to obtain a verified copy
- **THEN** A verified copy of a published template MUST be obtained only under that
  key's shared lock, and MUST independently verify, while copying, that the
  manifest parses to the expected format and key, that the top-level entries
  present are exactly the manifest's declared entries, and that every copied
  file matches the manifest's declared size and SHA-256 digest; a symbolic link,
  an extra hard link, or an entry of a different type than the manifest declares
  MUST cause the copy to fail rather than succeed silently.
- **AND** No part of this
  verification depends on the copying process's own trust of the manifest's
  origin: the manifest only names what to check, and the checks that decide
  pass or fail run only against the compiled key, the compiled placeholder
  identity and the shape assertion described above.

#### Scenario: Quarantine a defective template
- **WHEN** the cache evaluates evidence that a published template is invalid
- **THEN** A published template MUST be moved aside into a quarantine location, and
  never read as valid again under its key, only when a completed comparison
  against its own bytes returns a value other than the one expected: the
  manifest's declared format or key, the per-file verification above, the
  placeholder identity row checked during adoption, or the shape assertion.
- **AND** Every other failure reachable while building, publishing or copying a
  template — an engine crash, a lost or malformed reply, any deadline, an
  authentication failure, a lock acquisition that would block, a lock or
  manifest read error, or an I/O error during the copy — MUST leave every
  existing published template, for every key, untouched, and MUST be treated as
  ordinary failure rather than as a verdict against the template's bytes.
- **AND** The
  quarantine action MUST be bound to the identity of the specific template
  directory that was judged: it MUST re-check that the directory holding the
  published name still has the judged identity under the key's own exclusive
  lock before moving it aside, and MUST skip the quarantine, with a recorded
  warning and no error raised to the caller, if the identity no longer matches,
  the exclusive lock cannot be acquired without waiting, or the move fails.
- **AND** At
  most one quarantined directory per key is kept; an older one MUST be removed,
  best-effort, before a new one is quarantined.

#### Scenario: Keep project work independent
- **WHEN** a separate process is building or waiting for a template
- **THEN** Code that creates or opens a project MUST NOT wait for another process's
  template build or quarantine, MUST NOT remove another key's published template
  or quarantined directory, and MUST NOT remove any template lock file: lock
  files for this cache are permanent for the life of the cache directory.
- **AND** Any error
  encountered opening the `templates/` area, acquiring or verifying a key's own
  lock, or reading its manifest, MUST be treated the same as "no usable
  template for this key": the caller proceeds without one, not as an open
  failure, except in test-fixture warm-up, where the same errors MUST be
  reported rather than silently treated as absence, because fixture warm-up has
  no caller to send down a fallback path.

#### Scenario: A template is shared by every project on the machine

- **WHEN** two different projects, on the same machine and engine cache, each
  have a compiled template key that matches a currently published template
- **THEN** each project's creation is free to copy that same published
  `data/` tree, and copying it for one project changes nothing a later copy
  for a different project reads.

#### Scenario: A template build refuses to publish on a failed assertion

- **WHEN** a template build's own validation, shape check or byte scan fails
  before publication
- **THEN** no new directory is published under that key, any previously
  published template for that key is left exactly as it was, and the next
  attempt to use that key starts a fresh build under the same exclusive lock.

#### Scenario: Concurrent new projects never wait on a template build

- **WHEN** one process holds a key's exclusive lock to build or publish a
  template and a second process, for a different project, needs a template
  under the same key at the same time
- **THEN** the second process's attempt to acquire the key's lock does not
  block it: it proceeds immediately as if no template were available for
  that key, without reading any unpublished build or capture-stage directory.

#### Scenario: A verdict against the bytes quarantines; an engine failure does not

- **WHEN** a copy's per-file verification finds a digest or size mismatch
  against the manifest, or the manifest's declared format or key is wrong
- **THEN** the published template for that key is quarantined, identity-bound
  to the directory that was judged, and never read as valid again under that
  key; but when the same copy instead meets a lock contention, an I/O error,
  or any other failure that is not a completed comparison against the
  template's own bytes, the published template is left untouched and the
  failure is treated as ordinary.

#### Scenario: No open path garbage-collects another key or any lock file

- **WHEN** a process builds or copies a template for one key, in a cache
  whose `templates/` area also holds a published template, a quarantined
  directory and a lock file for at least one other key
- **THEN** every other key's published template, quarantined directory and
  lock file remain byte-identical and present afterward, and no lock file is
  ever removed by this process.

#### Scenario: A classifier refusal is engine-side evidence, not a verdict

- **WHEN** the shared template-shape check or the main-pool classification
  it depends on refuses to classify a retained migration branch found on a
  copy or on the build engine
- **THEN** that refusal is reported as an ordinary engine-side failure and
  MUST NOT, by itself, be treated as a verdict against a template's bytes.

#### Scenario: An older client fails closed on an unrecognized rejection

- **WHEN** a supervisor reports the typed template-rejection response and the
  connected client's build predates that response variant
- **THEN** the client fails closed with a parse error on the unrecognized
  reply rather than treating it as success or silently discarding it.

### Requirement: Store creation path selection

When a writable open finds the active store absent and recovery has found no
completed stage to reuse, Kuru MUST choose how to create the store before
starting any engine for it, and MUST NOT run more than one creation attempt
from the template in that open.

#### Scenario: Choose how to create a store
- **WHEN** Kuru needs a new managed store
- **THEN** Kuru MUST take the cold staged build (initialization, an optional legacy
  import, every schema step, validation and `ready.json` in a private staging
  directory), never reading, building or copying a template, when a legacy
  import is present, when the open is configured with an explicit engine binary,
  or when a test fixture explicitly requests the cold path.
- **AND** For every other new
  store Kuru MUST create the store from the per-machine store template of its
  engine cache and compiled key:
  - When a template is published for that key, Kuru MUST copy it into a new
    staging directory under the key's shared lock, write the stage's identity
    record last, and run the stage's one engine start, which adopts the copy,
    validates it, checks the template shape and publishes `ready.json`, before
    the unchanged quiescence, move onto the active path and active start: two
    engine starts in all, with no schema step run for this project.
  - When no template is published for that key and the key's exclusive lock is
    free without waiting, Kuru MUST first build and publish the template on one
    engine, running the schema chain once, and then copy this project's stage
    from the template it built, or from the build's verified stage when
    publication failed, before the same adoption start and active start: three
    engine starts in all, and the schema chain runs once for the machine and
    key.
  - The cold staged build keeps its own engine starts.

#### Scenario: Run the selected creation path
- **WHEN** the memory layer hands store creation to a worker
- **THEN** A creation worker MUST perform the copy, the build and the stage's engine
  start.
- **AND** It MUST own the project's startup lock for that work, and the
  template key's lock while a copy or build runs (the build's exclusive lock as
  the build engine's reap guard, and every copy's lock held by the thread that
  writes it), in the ownership shape of the migration worker: the opening frame
  MUST NOT hold either lock while that work is in flight, a cancelled open MUST
  leave the worker to finish, and the startup lock MUST return only after the
  engine started on the project's stage has been reaped.
- **AND** The template build
  engine runs on the key's build store, never on the project's stage, and the
  key's exclusive lock, not the startup lock, is its reap guard: when that
  engine's supervisor overruns its reap allowance, the guard passes to the
  background reaper and MAY be released after the startup lock has returned. No product opener waits on that guard.
- **AND** A later opener of the same project
  waits for the startup lock within its own startup deadline, then reuses the
  stage the worker left ready or finds it preserved.

#### Scenario: Recover from an unusable template
- **WHEN** the selected template path encounters a failure
- **THEN** Kuru MUST create the store cold instead, in a new staging directory and
  without surfacing an error, when a template this open did not build cannot be
  used now: the key lock is held by another process, the template root or the
  key's lock file cannot be opened, locked or verified, the published template
  fails its structural check (it is then quarantined, identity-bound and
  best-effort), or the copy from that template fails with a verdict against the
  template's bytes or an I/O error.
- **AND** This cold fallback MUST NOT apply to the
  copy from a template, or verified build stage, that this open's own build
  produced; that copy fails the open as described below. A copy that wrote
  anything MUST first be preserved under the interrupted-stage protocol without
  an engine start; only a verdict quarantines the template.
- **AND** A different project
  opened while a build for the same key is in progress MUST take the cold path
  at once and MUST NOT read any unpublished build or capture stage.
- **AND** Any failure of a template build the open started (its engine, its own
  validation and shape assertions, its capture and byte scan, or its
  publication when no verified stage remains to copy from), any failure of the
  copy of this project's stage from the template that build published or from
  the build's verified stage, and any failure of the copied stage's own engine
  start, MUST fail the open with its error and MUST NOT be retried in that open,
  on the template path or the cold path, so the schema chain never runs twice
  in one open.
- **AND** The error MUST name the phase that failed: a failed copy after a
  successful build MUST NOT be reported as a failed build.
- **AND** When that
  failure is a verdict against the template's bytes (the copy's byte
  verification, adoption's placeholder, working-set or rewrite comparison, or
  the template shape), Kuru MUST also quarantine the published template the
  copy was taken from, bound to the identity it had when it was judged; a copy
  taken from the build's unpublished verified stage quarantines nothing and
  leaves that stage to the key's next sweep.
- **AND** Every other failure, including an
  I/O error during the copy and a mismatched compiled template key, MUST leave
  every template untouched.
- **AND** The unready stage is preserved: a copy remnant
  under the interrupted-stage protocol without an engine start, by the creation
  worker when the copy fails and otherwise by the next open's recovery, when
  the failure came before the stage's engine was serving, and by the staging
  job itself after.

#### Scenario: An ordinary new project copies a warm template in two starts

- **WHEN** a new project is opened on a machine whose engine cache holds a
  published template for the process's compiled key
- **THEN** the project's stage is copied from that template, adopted,
  validated and marked ready on one engine start, then activated with the
  active start, so the open makes two engine starts and runs no schema step.

#### Scenario: The first project for a key builds the template once, in three starts

- **WHEN** a new project is opened with an engine cache that holds no
  published template for the process's compiled key, and no legacy import,
  configured engine binary or cold request applies
- **THEN** Kuru builds and publishes the template on one engine before
  copying this project's stage from it, the open makes three engine starts,
  the schema chain runs once, and a later new project copies the published
  template in two.

#### Scenario: Legacy import and a configured engine binary stay cold

- **WHEN** a new project's open carries a legacy import, or the open is
  configured with an explicit engine binary
- **THEN** Kuru takes the cold staged build without reading, building or
  copying any template.

#### Scenario: A busy, unreadable or damaged template sends the opener cold

- **WHEN** a new project's open meets a key lock another process holds, a
  lock or manifest error, a template that fails its structural check, or a
  verdict or I/O error while copying a template this open did not build
- **THEN** the open completes on the cold staged build without a
  template-specific error, any partial copy is preserved without an engine
  start, and only a verdict against the template's bytes quarantines it.

#### Scenario: A verdict on the copy's own engine fails the open and quarantines

- **WHEN** a copied stage's engine start refuses the copy's placeholder
  identity or template shape
- **THEN** the open fails with the typed template verdict and no retry, no
  store appears at the project's active path, the unready stage is preserved,
  and the template it was copied from is quarantined; an engine failure of
  that start instead leaves the template untouched.

#### Scenario: A failed template build fails the open without a cold retry

- **WHEN** a new project's open builds the template for its key and that
  build's validation, shape assertion or byte scan refuses its result
- **THEN** the open fails with that error after the build engine's single
  start, makes no other engine start, runs no cold staged build, publishes
  and quarantines nothing, and leaves no store at the project's active path.

#### Scenario: A failed copy from the template this open built fails the open without a cold retry

- **WHEN** a new project's open builds and publishes the template for its key,
  and copying this project's stage from that template fails with a verdict
  against its bytes or an I/O error
- **THEN** the open fails with an error that names the copy from the
  template this open built and does not report a failed build. The build
  engine's single start is the open's only engine start, and no cold staged
  build runs. The copy remnant is preserved under the interrupted-stage
  protocol without an engine start, and no store appears at the project's
  active path. A verdict quarantines the template this open published, so
  the next new project builds again. An I/O error leaves it published, so
  the next new project copies it in two engine starts.

#### Scenario: A concurrent new project never waits on another project's template build

- **WHEN** one project's open is building and has not yet published a
  template for a key, and a second, different project is opened at the same
  time
- **THEN** the second project's open does not wait for the build: it takes
  the cold staged build at once and completes with its own engine starts,
  independently of when, or whether, the first project's build publishes.

### Requirement: Migration publication records

Kuru SHALL maintain a durable table of publication records on `main`,
versioned with the schema, naming for every recorded main-registry step its
target version, exact branch name, exact base commit, receipt operation and
definition digest.

#### Scenario: Record a migration transition
- **WHEN** a schema migration attempts publication or recovery
- **THEN** The schema-authority join SHALL treat this table as
  authority, exempt from the zero-rows rule that an otherwise-empty template or
  store enforces on project-data tables. A record for an in-progress attempt
  SHALL be checked against that attempt's own branch, base, receipt and
  definition before the attempt is treated as complete.

#### Scenario: Attempt validation checks its own record

- **WHEN** an in-progress migration attempt at or above the publication-record schema version is validated before publication
- **THEN** Kuru requires the attempt's publication row to name the attempt's own branch, exact base, receipt operation and definition digest, and fails the attempt without publication if any of these disagree.

#### Scenario: Template carries publication records

- **WHEN** a store template is built or a store is copied from one
- **THEN** every retained main-registry branch the template's compiled registries name is also recorded in the publication table, and the template-shape check verifies those records as it verifies every other authority row, treating the publication table as authority rather than as project data that must be empty.

### Requirement: Pooled SQL session reuse

Kuru SHALL return a reusable pooled SQL session inline before the task's next statement. A durable writer MUST reuse a session only after receipted success without a session-state change. Other writes MUST end the session before reconciliation. A return that stalls MUST close the connection and preserve any receipted success. Reuse MUST preserve authentication, identity checks, acquisition bounds and the prohibition on replaying a timed-out acquisition.

#### Scenario: Session state changes
- **WHEN** a committed writer selected another branch or set a session variable
- **THEN** it ends the connection even with a durable receipt

#### Scenario: Sequential statements on a fresh pool
- **WHEN** a task runs several statements and a read transaction one after another on a pool that holds one idle session
- **THEN** no new connection authenticates

#### Scenario: Receipted writes
- **WHEN** a writable store completes several receipted writes in sequence on its main, candidate or usage pool
- **THEN** each write reuses the pool's session and no new connection authenticates

#### Scenario: Uncertain or rejected write
- **WHEN** a write's outcome is not a receipted success
- **THEN** its SQL session has ended before the outcome is reconciled, and the pool no longer holds it

#### Scenario: Receipted write whose return outlasts its budget
- **WHEN** a receipted write's session return stalls through a statement interval after the receipt
- **THEN** the write remains successful and its connection closes when the return interval ends

#### Scenario: First connection whose return outlasts its pool attempt
- **WHEN** a pool created after memory is open has a first connection return that stalls for a full statement interval after successful authentication
- **THEN** the creation fails, the connection closes and no pool is retained for the branch
- **WHEN** a pool created while memory is opening has a first connection return that stalls for a full opening silence interval after successful authentication
- **THEN** the pool still opens, that connection is closed, and identity verification authenticates its own connection under its own deadline

### Requirement: Diagnosed memory pool acquisition timeout

Each pool's lifetime SQLx acquisition ceiling MUST equal the statement interval. A pending acquisition SHALL respect the remaining interval of its work and any earlier explicit deadline. The first acquisition while opening retains its startup bound. Authenticated checkout, rows, completed statements and release MAY renew inactivity checks. Only measurable progress may renew a wait. An acquisition failure before dispatch MUST NOT make a write uncertain.

#### Scenario: An acquisition reaches its bound
- **WHEN** a pending checkout ends at the statement interval or the pool ceiling
- **THEN** the caller's error chain includes a bounded diagnostic naming the branch, ending bound, budget, remaining share at checkout, wait class, maximum, size, idle and checked-out counts, elapsed wait and authentication callback counts since pool creation and during this wait. Only a callback entered during the wait contributes its phase. The diagnostic excludes SQL text, credentials, endpoints and paths.

#### Scenario: A callback was never reached
- **WHEN** a connection was being checked, released or authenticated over TCP and MySQL but no new identity callback began
- **THEN** the diagnostic reports that common observation without claiming which step stalled

#### Scenario: Diagnostic sampling
- **WHEN** an acquisition remains pending past the slow-acquire threshold
- **THEN** Kuru logs its wait but the threshold cannot decide success or failure

#### Scenario: Long productive operation
- **WHEN** a mutation, session catalog update, usage change or candidate creation completes successive preflight reads after acquiring the writer guard
- **THEN** each completed step renews the interval, including receipt and schema checks, the candidate head and the base. Checkout, connection identity, validation, transactional results, release and the new candidate's pool creation each retain a full inactivity check. No individual stall may last indefinitely.

#### Scenario: Candidate and usage maintenance
- **WHEN** promotion, status transition, deletion, exclusion, private reconciliation or usage validation reads or writes data
- **THEN** productive steps have their own inactivity checks. Unchanged session observations do not extend retirement. The write guard, pending evidence and reconciliation after ending an uncertain session retain their existing order.

#### Scenario: Branch pool after open
- **WHEN** a branch pool is created after opening
- **THEN** the first acquisition, first connection return and each verified identity query renew the statement interval. A stalled step fails creation without publishing the pool.

#### Scenario: Contended pool
- **WHEN** every connection of a pool is held and another acquisition reaches its bound
- **THEN** it fails naming a wait for held connections with the pool's size, checked-out count, the bound that ended the wait and its budget, and the chain contains SQLx's pool timeout only when the pool ceiling, not the statement budget, ended the wait

#### Scenario: Stalled identity callback
- **WHEN** a pool with spare capacity must open a connection whose identity callback does not finish within the bound
- **THEN** the acquisition fails naming a new-connection wait, the callback phase reached and one connection entering the callback during the wait

#### Scenario: Wait with no identity callback reached
- **WHEN** a pool with spare capacity times out while no new connection reached the identity callback during the wait, including when a TCP or MySQL handshake has not finished
- **THEN** the acquisition names a wait with no new connection reaching the identity callback and reports no connection phase

#### Scenario: Cancelled release
- **WHEN** a session's release is cancelled after the pool has taken its connection, and a later acquisition reaches its bound
- **THEN** the cancelled session is not counted as checked out, and the wait class reflects only the sessions Kuru work still holds

#### Scenario: Slow but successful contended acquisition
- **WHEN** every connection of an open pool is held past the slow-acquire threshold and one is released inside the waiting statement's budget
- **THEN** the waiting acquisition succeeds, and a diagnostics record names it as still waiting

#### Scenario: Budget expired in execution
- **WHEN** a statement's budget expires after its acquisition has completed
- **THEN** the error names the elapsed statement budget and carries no acquisition timeout diagnostic

#### Scenario: Acquisition failure before a write
- **WHEN** a receipt-bearing write's acquisition fails before its first statement
- **THEN** the write fails with that cause and no uncertain outcome is recorded

#### Scenario: Contended receipt-bearing write
- **WHEN** a receipt-bearing write waits for a pool connection
- **THEN** the acquisition ends on success, explicit refusal or silence. A completed earlier read cannot consume its interval. After dispatch, an unproved outcome still requires the exact receipt and uncertainty fence.

#### Scenario: Identity rejection on a retained pool
- **WHEN** a new connection of an open pool is rejected by the identity callback with an authored mismatch
- **THEN** the acquisition fails at once naming the mismatch with no acquisition timeout, and every later acquisition on that pool fails the same way

#### Scenario: Identity rejection during post-open pool creation
- **WHEN** a pool created after memory is open has its first connection rejected by the identity callback with an authored mismatch
- **THEN** the creation fails at once naming the mismatch with no acquisition timeout, and no pool is retained for the branch

#### Scenario: Post-open pool creation outlasting the slow-acquire threshold
- **WHEN** a pool created after memory is open has a first connection whose authentication outlasts the slow-acquire threshold but finishes inside its creation budget
- **THEN** the creation succeeds and the pool's lifetime acquisition ceiling equals the memory statement budget

### Requirement: Atomic revision-conditional state publication

Current writable memory SHALL expose state row versions and atomically compare
all requested expectations before publishing any values in a batch.

#### Scenario: Write state against a known revision
- **WHEN** a caller supplies the expected revision for a state publication
- **THEN** Expectations
  SHALL distinguish an absent key from an existing version, each expected key MUST
  be written, and duplicate, malformed, oversized or empty conditional requests
  MUST fail without mutation or receipt. Every actual overwrite of a state row
  SHALL advance its nonnegative version, including unconditional checkpoints;
  new rows SHALL start at zero.
- **AND** Overflow MUST fail without partial publication. A stale expectation SHALL return a typed key/expected/actual refusal and create
  neither a durable receipt nor a revision. Accepted work SHALL retain the ordinary
  exact receipt and uncertain-write recovery guarantees. Versioned operations MUST
  refuse historical schemas without mutating them.

#### Scenario: Concurrent compare and publish
- **WHEN** two writers publish against the same observed version
- **THEN** exactly one succeeds and the other receives a stale refusal; retry
  using the new version can succeed without erasing the winner

#### Scenario: Mixed batch has a stale key
- **WHEN** any expected key is stale while companion keys would otherwise succeed
- **THEN** no key, receipt or revision changes

#### Scenario: Ordinary checkpoint intervenes
- **WHEN** an unconditional write or checkpoint overwrites an observed key
- **THEN** the earlier version expectation is stale even if values are equal

#### Scenario: Accepted response is lost
- **WHEN** a conditional mutation commits but its response is lost
- **THEN** exact unit receipt recovery proves that mutation without replaying it

#### Scenario: Schema migration preserves state
- **WHEN** schema 8 upgrades to the row-version schema
- **THEN** state values and legacy topology bytes are retained with zero versions
  and an older writable registry refuses the result without changing it

### Requirement: Bounded consistent state batch reads

Memory SHALL return one consistent SELECT batch in requested order, including
explicit missing values, for at most 256 distinct validated state keys.

#### Scenario: Read related state values together
- **WHEN** a caller requests a batch of state keys
- **THEN** Empty
  reads SHALL return an empty batch. A current-schema versioned batch SHALL return
  each value and its version from that same snapshot. Historical value-only batch
  reads SHALL remain supported; versioned batches MUST refuse historical schemas
  without effects. Invalid or excessive input MUST fail before mutation; exports
  SHALL remain value-only.
- **AND** Small batch reads SHALL retain their 16 MiB cumulative
  stored-JSON bound with streamed consumption and SQL suppression of individually
  oversized values. Scalar APIs SHALL retain their existing size behavior.
- **AND** Conditional publication SHALL retain its key/count/expectation constraints and
  validate the exact complete request against the existing 100 MiB managed service
  envelope before mutation or receipt; it SHALL NOT inherit the small-read byte
  bound as a membership or graph limit.

#### Scenario: Ordered keys and a missing row
- **WHEN** a bounded batch requests existing keys out of database order and an absent key
- **THEN** results preserve request order and include the absent key with no value

#### Scenario: Invalid batch
- **WHEN** a request has duplicate or more than 256 keys
- **THEN** memory refuses it without changing values, receipts or revisions

#### Scenario: Coherent publication tokens
- **WHEN** a writer changes multiple state rows together while a versioned batch reads them
- **THEN** every returned value and version comes from one snapshot, preserving request order and explicit missing rows

#### Scenario: Formerly legal larger conditional membership
- **WHEN** a conditional membership request exceeds 16 MiB but fits the exact complete managed service envelope
- **THEN** the ordinary atomic conditional operation accepts it without a separate domain operation

### Requirement: Immutable selected-view state read cuts

Memory SHALL expose a checked committed-revision state cut for the selected live
or candidate view.

#### Scenario: Pin a selection for subsequent reads
- **WHEN** a caller obtains or uses a read cut in a selected memory view
- **THEN** All versioned point reads and ordered binary-prefix pages
  SHALL use that same immutable revision. No SQL transaction or writer lock SHALL
  be held between requests. Pages MUST bound row count and encoded reply bytes,
  allowing one larger row when it fits the exact existing service envelope; no
  small-batch limit SHALL become a new retained graph or scalar limit.
- **AND** Explicit
  close MUST release this cut's resources without closing another shared reader.

#### Scenario: Updates occur between pages
- **WHEN** membership, session or reports change after a cut is captured and before later pages
- **THEN** every cut read retains the original revision's complete values and versions while new cuts observe the accepted updates

#### Scenario: Large retained state inventory
- **WHEN** more than 256 report rows or a formerly legal row exceeds the small batch target
- **THEN** bounded pages make progress and preserve every retained identity without imposing a graph or 16 MiB scalar cap

#### Scenario: Reader closes
- **WHEN** one cut is closed while another reader holds the same revision
- **THEN** the closed handle refuses further reads and the other reader remains valid

### Requirement: Compatible topology state materialization

The next schema migration SHALL split the then-latest canonical legacy topology
into membership and every per-identity report inside its existing staged build
transaction before version advancement.

#### Scenario: Read the stored topology
- **WHEN** the runtime reconstructs parts and relationships for a selected view
- **THEN** Membership SHALL contain parts and
  relationships using `membership.v1`; report keys SHALL use lowercase SHA-256 of
  exact identity UTF-8 with `state_report.v1` records retaining that identity and
  raw report. Migration MUST preserve original topology bytes and raw copied
  member/report fields, including archived and extra report identities.
- **AND** Ambiguous
  legacy project focus SHALL remain unassigned. Malformed sources, identity/hash
  mismatches and conflicting destinations MUST refuse atomically without partial
  live publication. Historical branches SHALL remain inspectable without rewrite.

#### Scenario: Legacy extra report identities
- **WHEN** valid legacy state maps contain archived, slash-containing or long extra identities
- **THEN** all reports round-trip with exact identity and payload under bounded hashed row keys and the original topology stays byte-identical

#### Scenario: Split destination conflicts
- **WHEN** an existing membership or hashed report destination disagrees with the legacy materialization
- **THEN** migration refuses before schema advance and leaves active legacy data unchanged

### Requirement: Clean private candidate merge proof

Candidate reconciliation SHALL preserve immutable creation/reconciliation provenance separately from its effective checked promotion base.

#### Scenario: Check a proposed merge
- **WHEN** Kuru evaluates evidence for incorporating candidate changes into live memory
- **THEN** The owner MUST compare only exact committed revisions, require candidate/live schema parity, and keep existing default conflict/constraint refusal. Any merge failure or explicit overlap MUST leave the original candidate head and live head unchanged and the private working set clean, or retain uncertainty until cleanup is proved.
- **AND** Committed reconciliation MUST retain versions and rows from disjoint write sets, with exact request-bound target/parent evidence sufficient for restart recovery. Historical candidates MUST remain inspectable and SHALL NOT be merged across schema generations. No row conflict may be resolved automatically and no later state version may be reset by reconciliation.

#### Scenario: Clean merge retains both sides
- **WHEN** a current-schema candidate and live contain disjoint committed changes
- **THEN** private reconciliation retains both sets and versions, records exact merge provenance and permits only fast-forward publication of its proven target

#### Scenario: Collision does not become a silent overwrite
- **WHEN** the two branches conflict on membership, message identity, another row or a constraint
- **THEN** conflict remains explicit, both original heads and history remain readable, and the candidate working set is clean before another mutation is admitted

#### Scenario: Historical schema stays historical
- **WHEN** an open candidate predates live schema evolution
- **THEN** reconciliation refuses before merge, preserving its exact branch/history for inspection and explicit checked resolution

### Requirement: Restored storage authority and historical scope

A verified restored activation SHALL distinguish target canonical storage identity from retained historical namespace and SQL-origin provenance.

#### Scenario: Resume after restoration
- **WHEN** a restored project is opened for active work or historical inspection
- **THEN** Its backward-compatible activation/identity records MUST bind the checked backup/root, source instance/scope and authorized target remap. Fresh external credentials/store instance/generation SHALL own the target; copied SQL-origin rows and durable receipts remain historical data, not source attachment authority.
- **AND** Runtime/CLI namespace consumers and owner session-mutation checks SHALL use the checked retained history scope while attachment, native driver and maintenance checks retain target-canonical identity. Ordinary unrestored format-1 stores MUST remain compatible. Stale source/target handles MUST NOT open, recreate or mutate the other store through matching namespace text.

#### Scenario: Resume a remapped restored session

- **WHEN** a runtime admits an old session from a verified remapped target
- **THEN** it reads the retained session/private history keys under a fresh target claim and cannot reuse a source connection or native lease as target authority

#### Scenario: Backup of an already restored target

- **WHEN** the target later creates another backup
- **THEN** the manifest distinguishes its immediate source storage authority from the original SQL/history provenance, and another restore creates fresh authority again

### Requirement: Startup observes verified engine progress

An owned engine start MUST wait through advancing bootstrap and opening pool work. Each stalled phase MUST fail or close its stalled connection under its existing safeguards. A progress report MUST NOT authorize access or replace an authenticated final response. The supervisor MUST retain its lifecycle lease until the owned Dolt process has been reaped.

#### Scenario: Observed private startup
- **WHEN** an opener requests progress over its private supervisor channel
- **THEN** only increasing completion counts extend the readiness wait. A repeated, malformed or decreasing count is refused. Requests without this option retain one terminal response.

#### Scenario: Foreign or silent engine
- **WHEN** a reserved port is taken by another listener, or the owned engine stalls
- **THEN** an unverified connection cannot extend startup. Only an owned premature exit with the precise port collision diagnostic permits a bounded retry. The failure retains the last relevant mismatch or stalled phase.

#### Scenario: Opening authentication
- **WHEN** readiness consumed most of a window before the initial authenticated probe or an opening pool starts
- **THEN** the completed step allows a fresh startup window. An authored identity rejection remains terminal and ordinary post-open pool budgets are unchanged.

#### Scenario: Startup cancellation
- **WHEN** the parent disappears or the private channel fails
- **THEN** the supervisor cleans up its owned child before releasing its lease, without treating a prior progress count as readiness.

### Requirement: Newer data has an actionable refusal

An observed project or usage schema above the executable's supported maximum SHALL produce a distinct newer-memory refusal before data access, migration or activation. User diagnostics MUST identify the affected schema, both versions, unchanged data and the need for a newer Kuru. Direct opens, the checked private service and backup verification or restore MUST preserve this condition.

#### Scenario: Older executable opens newer data
- **WHEN** the executable finds a newer committed project schema or usage ledger
- **THEN** it exits unsuccessfully with the named diagnostic and leaves branches, revisions and working sets unchanged.

#### Scenario: Newer peer or backup
- **WHEN** a checked service advertises a newer schema or an incoming backup contains one
- **THEN** the client reports the same refusal without admitting a session or publishing the backup.

### Requirement: Earlier worktree stores stay independent

A verified linked workspace with an earlier store at its exact directory SHALL announce that store once during session launch. Sessions MUST keep using shared project memory. A person naming the separate store MUST be able to inspect and export its current records, revisions and session catalog, or confirm its independent purge. Inspection MUST NOT initialize, migrate, repair or merge that store.

#### Scenario: A conversation after linking
- **WHEN** a user starts and continues a session after the directory becomes a verified worktree
- **THEN** Kuru offers a command for the prior store. After the notice is delivered the same launch path does not repeat it. No prior row enters the shared project or changes in the separate store.

#### Scenario: Historical inspection
- **WHEN** the user names a worktree's separate store to read status, history or sessions or to export memory or a conversation
- **THEN** Kuru identifies the directory, validates the existing supported schema, and uses read-only access. It refuses mutation, session admission, missing scope, invalid identity and unrelated paths.

#### Scenario: Independent removal
- **WHEN** the user names the separate store and explicitly confirms its purge
- **THEN** Kuru acquires the corresponding maintenance and native cleanup authority and purges only that scope. The shared project and existing backups survive.

### Requirement: Stable logical message identities

Every stored message SHALL have one identity combining its retained project history, logical namespace and signed sequence. The privileged memory API MUST check the namespace provided by the caller and any session constraint independently of the requested identity. A lookup returns the exact typed row with its recorded attribution or definite absence in that scope. Physical layout names MUST stay outside movable identities.

#### Scenario: Move and reopen

- **WHEN** a part or relationship history or its notes move to a new layout, the project reopens or a checked backup is restored
- **THEN** each retained row still has the original identity.
- **AND** legacy rows keep their original signed sequence, exact text and nullable session evidence.

#### Scenario: Refuse another scope

- **WHEN** a caller presents a foreign namespace or project, or requests a row outside the authorized session
- **THEN** no message content is returned, even for a valid sequence in that other scope.
- **AND** a missing lookup cannot choose a neighboring row.

#### Scenario: Forgotten sequence

- **WHEN** the newest note is forgotten and the store is reopened before appending another
- **THEN** lookup of the old identity in current memory returns definite absence and the new note has a different identity.

### Requirement: Pinned message pages and earlier revisions

Direct, attached and read-only inspection SHALL support older and newer traversal from either end or an exact named row. Each page MUST bound row count and serialized bytes, identify the selected view and revision, report whether that view has advanced and provide a continuation exactly when further rows remain. Continuation MUST stay at the captured commit. An explicit earlier revision MUST be labelled historical.

#### Scenario: Live changes between pages

- **WHEN** another session appends, forgets or promotes a candidate with an earlier sequence
- **THEN** continued traversal returns each row from the captured revision once in the requested order and signals the live change.
- **AND** a new traversal sees the new revision.

#### Scenario: Scoped continuation

- **WHEN** a cursor belongs to another store instance, project, view, namespace, session or direction, names an unreachable revision or lacks its exact anchor
- **THEN** a typed refusal identifies the failed continuation without returning any message content.
- **AND** starting at an absent named message or encountering an oversized first row fails explicitly.

#### Scenario: Earlier inspection

- **WHEN** the user explicitly reads a revision before a forget or layout move
- **THEN** the authorized lookup uses that revision's layout, schema and message content with historical provenance.
- **AND** the historical material does not enter actor context or live history through that read.

### Requirement: Revision-bound attribution for individual writes

A mode-attributed mutation SHALL commit its generation, session when applicable, turn or operation and the responsible writer for each write in the same transaction as the content. A part or relationship writer SHALL identify its instruction by digest. Runtime writes MUST identify no actor. Inspection MUST separate unrecorded history from storage work and recorded modes.

#### Scenario: Mixed and candidate writes

- **WHEN** two actors and the runtime supply separate state writes in one transaction
- **THEN** inspection identifies the writer of each key without storing its text or instruction in the attribution
- **AND** promotion or restore preserves the original version, writers and operation

#### Scenario: Bounded revision reads

- **WHEN** a person requests history or a specific revision
- **THEN** listing carries a bounded version projection and detailed lookup requires a canonical hash reachable from the selected view
- **AND** any requested membership corresponds to that exact revision

#### Scenario: Existing, malformed and oversized data

- **WHEN** a revision predates attribution
- **THEN** the original message and rows remain intact and an unknown writer never acquires a current version
- **AND** oversized, incomplete or inconsistent attribution cannot supply a valid detail record

### Requirement: Compare named project memory revisions

A provider-free read SHALL compare two reachable project commits or exact retained candidate heads by logical record and owner, optionally selecting one identity. It MUST return deterministic additions, removals and changes within record and byte bounds, with the exact number of matching records omitted. It SHALL leave source data, history and candidate refs untouched.

#### Scenario: Compare layouts and schema versions

- **WHEN** a person compares two main revisions across a layout or supported schema change
- **THEN** the comparison resolves each side with its recorded layout and schema and ignores operation receipts, physical moves, row versions and bookkeeping
- **AND** it groups notes, conversation rows, compaction summaries, membership, relationships and state reports under their own kinds
- **AND** only durable notes and explicitly designated belief records count as beliefs.

#### Scenario: Inspect a retained candidate

- **WHEN** a person compares an exact retained ref, base and head to a named main revision
- **THEN** the result is bounded metadata with no text from the candidate
- **AND** neither the candidate nor main is promoted, changed or opened for writing.

#### Scenario: Selected views must be provable

- **WHEN** either selection is malformed, absent, unreachable, ambiguous or moved
- **THEN** the operation refuses with a typed reason and never reports an empty comparison as success.

#### Scenario: Limited and confidential projections

- **WHEN** an operator limits output or selects one mode and owner
- **THEN** totals and omissions cover only the matching rows
- **AND** a live note excerpt requires a verified durable note address
- **AND** the comparison never discloses conversations, private deliberation, reasoning or raw state and cannot be accessed by a model or tool.

#### Scenario: A learned value changes without a stage

- **WHEN** a person compares committed revisions across a change to a learned parameter or its undo
- **THEN** the comparison shows each changed parameter once, including when the mode has no tracks
- **AND** strength, threshold and range belong to the addressed part, while participation capacity belongs to the mode
- **AND** unchanged tracks and observation counters add no changes, and a revision without learned values remains readable.

### Requirement: Trace a selected record to the write that produced it

A provider-free operator read SHALL resolve a durable note or context summary at a checked main revision or exact retained candidate and identify the revision that introduced the record. It MUST distinguish a recorded turn, a known standalone operation and an unknown origin. It MUST use stored row and commit evidence without inferring a writer from timing or nearby commits. Context summaries MUST retain their own kind.

#### Scenario: Interleaved sessions and later changes

- **WHEN** a different session writes and a note's wording subsequently changes
- **THEN** looking up the original revision returns its recorded introduction
- **AND** looking up the later revision also identifies the later wording's write
- **AND** a layout move alone leaves that attribution intact.

#### Scenario: Independent operations and earlier data

- **WHEN** the producer was a manual compaction
- **THEN** the summary records its producing operation and invocation without claiming a turn or presenting it as a belief.
- **WHEN** an older note predates producer evidence
- **THEN** its introducing revision remains identifiable with an explicit unknown producer.

#### Scenario: Confidential reads

- **WHEN** the address belongs to another identity, was absent at the selected cut, names a conversation row or uses an unresolved candidate
- **THEN** the read refuses without revealing any content.
- **WHEN** the lookup succeeds
- **THEN** it discloses origin metadata alone and leaves memory and the selected ref unchanged.

### Requirement: Retained A2A origin

Inbound A2A sessions and turns SHALL retain a checked conversation binding under the project. Turn metadata SHALL distinguish ingress from ordinary calls and preserve role, status time and interruption evidence with the authoritative turn. Exact reuse MUST match the retained context, role, prompt and endpoint. Historical entries without ingress proof MUST remain readable locally and ineligible for inbound reuse.

#### Scenario: Wrong origin

- **WHEN** a caller presents a different role, target, context binding or non-ingress origin against a retained message
- **THEN** an answer cannot be recovered by matching the local identifier or session name alone.

#### Scenario: Interrupted delivery

- **WHEN** an inbound request stops before or after possible dispatch
- **THEN** the checked settlement preserves interruption and any uncertainty, admits a fresh message after cleanup and prevents automatic replay of the interrupted work.

### Requirement: Bounded ingress evidence on a state cut

The checked project main state cut SHALL expose a read-only, ordered page of session binding and journal settlement evidence for inbound agent work. It MUST retain the existing row, byte and owner limits. It MUST withhold message bodies, labels, event details and unrelated state. A page MUST NOT confer task access solely because a key matches the machine-generated prefix.

#### Scenario: Separate listing and detail reads

- **WHEN** a listener pages agent evidence while another client changes the project
- **THEN** the evidence and selected detail reads remain on the original committed revision, and a new cut can observe the updates.

#### Scenario: Ineligible view or continuation

- **WHEN** an attachment requests a different history scope, a candidate, a closed cut or a cursor from another cut or projection
- **THEN** the operation fails without returning records.

#### Scenario: Mixed agent and local state

- **WHEN** a matching prefix contains complete ingress records, unrelated local rows and private provider events
- **THEN** the page retains the origin and settlement metadata required for runtime checks, omits private bodies and provides no origin for unrelated rows.

### Requirement: Chronological modeled state

Each new accepted modeled state report SHALL append one immutable report to that project's mode and identity stream in the same write as its current value. Each row MUST name its origin session and turn or operation and its recording time. Current state and timeline SHALL reconcile through the same receipt. Reading a page MUST preserve the existing source identity and revision rules.

#### Scenario: Repeated reports survive a restart

- **WHEN** a part reports the same modeled activation in more than one turn and the writer reconnects after an accepted write loses its reply
- **THEN** the reports each appear once in store order with their own note and origin, and the current value is the last accepted report.

#### Scenario: Existing scalar state

- **WHEN** a project has a report from a version that retained only the current state
- **THEN** that current value remains readable and the timeline contains no invented historical row.

### Requirement: Forget one modeled state report

An explicit authorized forget SHALL remove only the chosen report from the live project stream and advance its revision. If it was the most recent report the same transaction MUST publish the preceding value or a versioned absence if none remains. Earlier revisions SHALL remain intact.

#### Scenario: Repair the current projection

- **WHEN** the person removes a middle report, the latest and then the only remaining report
- **THEN** the first action preserves the current value, the second restores the remaining report, and the third leaves no current report.

#### Scenario: Foreign or missing row

- **WHEN** the selected sequence belongs to another project stream or was already forgotten
- **THEN** the command refuses without changing the current value or a neighboring report.

### Requirement: Origin stays with the addressed project note

The project database SHALL retain an optional, checked item origin alongside the addressed note on its selected view. A typed note write and its origin MUST commit together under the existing receipt checks. The project upgrade SHALL preserve earlier untyped notes and historical reads, and older writers MUST refuse the newer schema.

#### Scenario: Identity through change

- **WHEN** the owner revises a note, the person corrects it or the profile moves the owner's layout
- **THEN** the same project, mode, owner and sequence retain the same origin while another unit cannot read the note.

#### Scenario: Explicit forgetting

- **WHEN** the person forgets a typed note
- **THEN** the live note and origin disappear together and an unrelated new note cannot inherit either one.
- **AND** prior checked revisions remain historical.

#### Scenario: Earlier schema and service boundary

- **WHEN** a project with old rows upgrades or a typed note travels through the local service
- **THEN** existing content and sequence survive, new typed rows retain their origin, and incompatible service peers refuse admission.

### Requirement: Checked episode sources

Private history SHALL retain an attributed live turn where known. A committed episode SHALL name its owner, mode, logical project history, session, first and last source rows and turns, recording time and writing dream. Kuru SHALL preserve the note's address, text and evidence through authorized reads, remapping, export and restore. Older records without proof SHALL remain unproven.

#### Scenario: An earlier schema already contains a dream note

- **WHEN** the current owner upgrades a project with historical summaries
- **THEN** the earlier text and sequence remain readable, and no actor, turn or time is invented
- **AND** the upgraded schema admits a later episode with verified endpoints

#### Scenario: Restore after an identity layout change

- **WHEN** a person reads an episode after the owner moves physical locations or restores into a new root
- **THEN** its logical source is unchanged and its address resolves in that restored history
- **AND** the historical proof distinguishes alternate evidence even if the note wording is unchanged

### Requirement: Candidate episode coverage

A successful episode and its source cursor SHALL become live only on proved publication. Personal episodes SHALL retain their text and metadata on the selected personal candidate. Only progress evidence for that history is needed on the project candidate. Forgetting the episode SHALL leave its prior coverage and other records intact.

#### Scenario: Candidate rejection precedes a second attempt

- **WHEN** a rejected dream prepared an episode for an owner
- **THEN** the next accepted dream may cover the same span because the rejected cursor never became live

#### Scenario: Remove the only episode

- **WHEN** a person forgets a selected episode and dreams before any further settled work
- **THEN** the receipt identifies the removed note, the old revision still shows it and the dream cannot create another episode from that interval

### Requirement: Checked transfer ownership and single delivery

A project transfer SHALL have a bounded, session-local address and a marker free of wording. The service MUST couple a change of holder, release, delivery or forget to the exact current record in one checked operation. Earlier ordinary notes and classified origins SHALL retain their meaning.

#### Scenario: Concurrent or repeated transfer

- **WHEN** a slot is occupied or a stale holder tries to act
- **THEN** the operation is refused without losing or replacing the original
- **AND** an unknown write outcome must be reconciled before further mutation

#### Scenario: Release survives interruption

- **WHEN** a release commits and the service reply is lost
- **THEN** recovery converges on one durable effect and replay creates no second copy

#### Scenario: Forgotten contribution

- **WHEN** the person forgets a waiting message or carried item
- **THEN** no outstanding marker can later publish it or expose its wording
- **AND** a later use of the same slot is independent

### Requirement: Versioned digest coverage

A digest SHALL be an added record in the candidate's own notes. It MUST name the mode, owner, session, recording time, writing dream, direct sources and bounded transitive coverage. Neither staging nor promotion may change the original records. Substitution applies only to unchanged, covered sources in ordinary context with a current grant and an explicit policy.

#### Scenario: A digest covers an earlier digest

- **WHEN** the person inspects the newer digest before and after promotion
- **THEN** its links include the older digest and the earlier sources
- **AND** only the candidate sees the new record before promotion

#### Scenario: The person corrects a covered note

- **WHEN** the original wording changes, also on live memory while a dream still holds the digest on its candidate
- **THEN** the earlier coverage cannot hide the correction
- **AND** the earlier digest keeps its original links

#### Scenario: Parent and restored stores

- **WHEN** a permitted child reads a published digest or the person opens a restored backup
- **THEN** coverage follows the same checked logical owner and original sequences
- **AND** the child cannot write the parent

#### Scenario: Retention across dream undo

- **WHEN** a person reverses a membership change made in the same dream
- **THEN** the digest and its sources remain in memory

### Requirement: Protected value capacity

The next checked storage schema SHALL allow protected values to retain every accepted logical length. SQL filters and page limits MUST account for authenticated framing without widening the logical budgets. Upgrade MUST preserve ordinary unsealed values and keep older supported snapshots readable.

#### Scenario: Full label
- **WHEN** a session with the maximum accepted UTF-8 label is saved under sealing
- **THEN** it reopens unchanged while a label over the established maximum remains inadmissible

### Requirement: Revision identity across sealing

Sealing a project MUST preserve checked logical revision references and pending receipt resolution across the change in native hashes. Each translated revision MUST still meet the selected branch and reachability checks. A restored copy MUST retain historical reads and receive fresh store authority.

#### Scenario: An acknowledged write loses its reply
- **WHEN** the same checked project probes that operation after sealing
- **THEN** the original request proves its result, a different request is rejected and no mutation runs again

#### Scenario: Checked historical read
- **WHEN** a caller selects a prior revision after sealing or restoring a protected backup
- **THEN** the exact logical cut resolves with its original content and the owner's normal selection rules

#### Scenario: Damaged mapping
- **WHEN** a protected store cannot prove its complete recorded mapping
- **THEN** admission fails before a translated revision can authorize a read or write
