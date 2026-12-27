# project-memory-owner Specification

## Purpose
Define the private per-project storage owner, authenticated local attachments, bounded typed requests, and engine cleanup that later memory-service clients rely on.

## Requirements

### Requirement: One project owner controls the live engine

Kuru SHALL elect at most one writable memory service per canonical project and store. The starter MUST retain its election lock through authenticated readiness or the end of its readiness wait. The child MUST retain owner authority before opening storage and through Dolt reap. A stale endpoint, numeric PID or elapsed time MUST NOT authorize replacing or killing a live owner.

#### Scenario: Election followed by a held owner lock
- **WHEN** a starter or read-only inspection first acquires the election lock and encounters an active owner
- **THEN** it gets one fresh `startup_timeout_secs` interval for the owner. Repeated acquisition during inspection, a failed attach and unverified activity never extend it. The election wait itself has one such interval from command start. Only the elected starter observes its own spawned owner's progress.

#### Scenario: Maintenance crosses ownership phases
- **WHEN** maintenance wins election or the verified owner accepts retirement
- **THEN** each transition starts one fresh wait of the longer of the startup interval and the close allowance. A busy owner, missing endpoint, peer closure or unchanged lock never renews that wait. Only the verified locks allow maintenance.

#### Scenario: Windows service launch
- **WHEN** an independent service is launched on Windows
- **THEN** it first requests Job breakaway. Only access denied on that create with confirmed membership in a Job permits recreating mutable launch state and retrying once without breakaway. The contained owner stays independent of the starter handle and subject to that Job. Kuru cannot retry another create error, add an owned Job, expand ordinary process breakaway or claim survival after inherited Job closure.

#### Scenario: Two cold starters
- **WHEN** two independent processes start storage clients for the same cold canonical project at once and the elected owner is ready within `startup_timeout_secs` of the second client's start
- **THEN** both attach to the same service generation, one owner opens Dolt, and both committed storage operations remain visible

#### Scenario: Second starter during a slow owner start
- **WHEN** the elected owner keeps progressing beyond `startup_timeout_secs` from a second client's start
- **THEN** the second client fails with the election deadline, the first keeps waiting and attaches, and no second owner is spawned

#### Scenario: Starter exits after readiness
- **WHEN** the starter process exits while another authenticated client remains attached
- **THEN** the service and its owned Dolt supervisor remain available to that client

#### Scenario: Permitted Windows breakaway
- **WHEN** a Windows starter runs in a Job that permits explicit breakaway and exits after another client attaches
- **THEN** the service breaks away, survives closure of that starter Job, and retains the same owner generation and Dolt lifetime

#### Scenario: Inherited Windows containment
- **WHEN** a Windows starter belongs to a nonpermitting outer Job and the first breakaway create attempt is denied
- **THEN** one contained owner starts without breakaway, remains usable after the starter process exits while the outer Job is held, and retains its ordinary private endpoint, owner lock, and Dolt cleanup authority

#### Scenario: Outer Windows containment ends
- **WHEN** the nonpermitting outer Job closes after a contained owner has committed state
- **THEN** Windows terminates the contained owner and Dolt tree, and a later ordinary open recovers the committed store through the existing endpoint, owner-lock, lifecycle, and receipt rules without stale-lease takeover

### Requirement: Private generation-bound attachment

The owner SHALL accept only an authenticated local connection matching its protocol, canonical project path and scope, physical store instance, service generation, connection secret and schema version. Native endpoint permissions SHALL exclude other OS users; the system does not claim isolation from processes running as the same user that can read owner-private state. A rejected connection SHALL not gain a storage operation.

#### Scenario: Wrong identity
- **WHEN** a client presents a wrong project, store instance, generation, secret, protocol or schema
- **THEN** the owner rejects the handshake before reading a storage request and remains active

### Requirement: Bounded typed storage requests

The owner SHALL expose only enumerated storage operations over bounded request and response frames. Each response SHALL match the request ID and service generation. A broken or uncertain write response SHALL invalidate its attachment and SHALL NOT trigger automatic replay. Accepted mutations SHALL use the existing store's short serialization and durable receipt reconciliation.

#### Scenario: Concurrent typed writes
- **WHEN** two authenticated clients append typed messages concurrently
- **THEN** both committed messages remain readable from one owner without a general SQL execution endpoint

#### Scenario: Advancing authenticated transfer
- **WHEN** a client and owner exchange a bounded operation frame in several reads or writes
- **THEN** transferring bytes keeps the frame alive. The size check precedes allocation and memory admission remains bounded. Silence, closed peers and invalid messages cannot dispatch incomplete requests or prove an uncertain write.

#### Scenario: An untrusted peer delays authentication
- **WHEN** a connection provides only part of a private handshake proof
- **THEN** partial proof grants no authority or additional authentication interval. A cancelled writable exchange can retain its old connection while a replacement authenticates to the same owner.

#### Scenario: Advancing managed storage operation
- **WHEN** an authenticated typed operation completes several SQL steps, including steps in its owned write worker
- **THEN** the owner may send coalesced increasing counts for that request and generation. No other task, unchanged poll or elapsed interval can advance the count. The client may wait across repeated intervals and still needs a final result or existing receipt proof.

#### Scenario: Service cannot interpret operation progress
- **WHEN** a client and owner differ on support for progress outside the public history calls
- **THEN** the private protocol rejects the mismatch before any operation can dispatch

### Requirement: Attachment-bound idle cleanup

The owner SHALL retain the engine through every attachment and accepted operation. Once empty, it SHALL close immediately after authenticated handoff, starter departure or starter silence. It SHALL stop accepting and retire the endpoint and activity record, close the store and reap Dolt before releasing the owner lock. Pre-handoff failure SHALL follow the tagged activity record failure ordering.

#### Scenario: Last client disconnects
- **WHEN** the last attached client disconnects after the starter has attached and no accepted operation remains
- **THEN** the owner begins shutdown without waiting, retires its endpoint, and releases its owner lock only after owned Dolt cleanup

#### Scenario: Owner starts before its starter attaches
- **WHEN** a new owner has published its endpoint and another client attaches and detaches while the starter is still waiting
- **THEN** the owner keeps serving until its starter attaches within the startup budget, and the starter attaches to that same generation

#### Scenario: Client work outlasts other clients
- **WHEN** one attachment still holds the dream lease or has an accepted operation in flight and every other attachment has released
- **THEN** the owner keeps its engine until that attachment releases and the operation settles

#### Scenario: Cancelled call on a running client
- **WHEN** a running writable client's request is cancelled and it was that client's only connection
- **THEN** a running writable client keeps at least one authenticated attachment across the cancellation or request failure, without resending, so its next request succeeds on the same generation unless it loses its only attachment as described below

#### Scenario: Activity record retired before the store closes
- **WHEN** an owner begins shutdown after its starter has attached, after starter departure or silence, or on a failure it could not mark
- **THEN** the record is retired by rename then removal, after the endpoint retires and before the store closes, only while the owner still holds its owner lock, and the name is free for a successor at once.

#### Scenario: Starter leaves before attaching
- **WHEN** the elected starter exits or closes its private lifetime pipe before presenting its token
- **THEN** the owner retires once empty, without waiting for the startup window, cutting off a peer or using the pipe as proof of attachment.

#### Scenario: Unreached owner lacks a departure signal
- **WHEN** a legacy starter has no lifetime channel or a live starter stalls before attaching
- **THEN** the owner waits at most the startup silence budget measured from publication before retiring once empty. Unrelated clients cannot renew this wait.

#### Scenario: A running client loses its only attachment
- **WHEN** the owner closes that connection, refuses a replacement and ends the abandoned connection at its operation timeout before the next request, or the cancelled request is dropped outside an async runtime with no replacement
- **THEN** the owner MAY retire. The next request SHALL report a truthful connection error without retrying to hide it.

#### Scenario: Sequential reopen cost
- **WHEN** a new command starts after immediate owner retirement
- **THEN** it pays for a fresh start. In the retirement baseline on macOS arm64 release builds (10 samples, Ubuntu figure pending CI), median whole-command reopen including existing-project open and demo turn took 1.207 s immediately after close and 1.050 s after predecessor exit. Median close took 71 ms.

### Requirement: Tagged open activity record

An owner started with a starter token, which its starter passes as the existing optional trailing service argument, SHALL publish, in one bounded owner-private record beside its endpoint, the ordered open stages its own observed open has begun, excluding ready and the retained-install stages, and a progress count that advances only when its open reaches a distinct one-shot point or completes a bounded unit of work, never on a timer, inside a sleep, a retry iteration or a wait for a lock.

#### Scenario: Publish an open-stage transition
- **WHEN** a memory owner reports startup progress
- **THEN** Each stage report of the open and of its workers SHALL advance that count, and so SHALL every engine start's supervisor spawn call, its supervisor spawn and, on Windows, its private channel accept, and, while the open creates a project, its completed legacy import probe, its staging recovery check, each completed template copy, the stage identity write, the template stage's reap and the activation, so that no completed step of a creation between its `OpeningDatabase` report and its stage engine's readiness leaves the count unchanged.
- **AND** The count SHALL belong to that one open and SHALL NOT be advanced by any other open in the same process.
- **AND** Immediately before an open that has failed closes the engine it started, and only where that failure is returned from the open, the owner SHALL mark its open failing with a failure reason taken from the error's own text; its publisher SHALL write that mark and reason into the record at once, without delaying that close, truncating the reason at a character boundary so that the record stays within its limit, and the reason SHALL carry no starter token, tag or connection secret.
- **AND** An owner whose store has opened but which ends before its starter has attached, because its listener, endpoint publication or serve loop failed, SHALL likewise mark its record failing with that failure's own reason before its store closes, only while it holds verified owner authority, and SHALL await that one write as its retirement already awaits the publisher; it SHALL then close the store and reap Dolt, and only then retire the record, whatever that close returns.
- **AND** If it cannot verify its authority or that write fails, it SHALL retire the record before its store closes, so its starter still fails at once. The record SHALL be tagged with a SHA-256 derived value of the starter token, never the raw token, because the raw token admits a starter attachment.
- **AND** The record SHALL grant no authority: election, attachment, recovery and retirement MUST NOT read it, and it MUST NOT be used to decide ownership or to authorize a lock, attachment, spawn, termination or recovery; a change of the record's content MAY only extend, and its retirement after it was read or its failing mark MAY only end, its own starter's readiness wait.
- **AND** A failed publication or observation MUST NOT fail, cancel or delay the open or endpoint publication, and MUST NOT extend the client's readiness wait. While its publisher lives, the owner SHALL replace the record only by publishing a complete staged record over its name, so that the name is never absent between the first write and the record's retirement.
- **AND** A client SHALL present only a record carrying the value derived from the token it passed, SHALL read it at most once per readiness poll, after that poll's attach attempt and owner-exit check, and never after a successful attach, and MUST NOT acquire a lock, connect, or read inside a store directory to observe activity.
- **AND** The owner SHALL retire the record by rename then removal within its own close and on every error return of its open, never by a detached task, and SHALL remove only a record carrying its own tag. An owner started without a token SHALL publish no record and open as before.
- **AND** A client that observes another process holding owner authority without an attachable endpoint MAY report a project-ownership wait, and SHALL report service start when it proceeds to start its own owner.

#### Scenario: Record from a previous owner
- **WHEN** a record with another tag exists as a new owner starts
- **THEN** the starter presents none of its stages.

#### Scenario: Raw token as tag
- **WHEN** a record's tag equals the raw starter token
- **THEN** the client rejects the record and presents none of its stages.

#### Scenario: Publication fails
- **WHEN** the owner cannot write any record
- **THEN** the open and endpoint publication proceed unchanged, and the client presents only the stages it observed itself.

#### Scenario: Record replaced while read
- **WHEN** the owner replaces or retires the record while a client holds it open for reading, on any supported platform
- **THEN** the replacement or retirement succeeds or is retried, and the open is unaffected.

#### Scenario: Untokened owner
- **WHEN** an owner is started without a starter token
- **THEN** it publishes no record and opens and serves as before.

#### Scenario: Owner waits while the previous owner closes
- **WHEN** a new command starts while the previous owner has retired its endpoint but still holds its owner lock
- **THEN** the client reports a project-ownership wait, and after that lock is released reports service start and then ready.

#### Scenario: Failed open marks its record before closing its engine
- **WHEN** a tokened owner's open fails after it started its engine and that failure is returned from the open
- **THEN** the owner marks its open failing with a bounded reason from that failure before the engine's close begins, the record carries that mark and reason without the close waiting for the write, and the record is retired after that close and before the owner exits

#### Scenario: Owner ending before its starter attached marks its record before its store closes
- **WHEN** a tokened owner's store has opened and its endpoint publication or serve loop then fails before its starter has attached
- **THEN** the owner marks the record failing with a bounded reason from that failure, keeping its final stages and count, before its store closes, the close waits only for that one write, and the record is retired after the close and before the owner releases its owner lock

#### Scenario: Template creation keeps advancing until the stage engine is ready
- **WHEN** a tokened owner creating a new project from the store template is held at its first `supervisor-spawned`, after its `OpeningDatabase` report
- **THEN** its record's count is past the count that report left, from the completed legacy probe, staging recovery check, template copy, stage identity write and engine spawn call, while its stages are unchanged

#### Scenario: A creation held past one window still stalls
- **WHEN** that owner stays held for longer than `startup_timeout_secs` after its last advance
- **THEN** its starter fails with `memory service readiness deadline exceeded`, naming `OpeningDatabase`, a count past that report's and, when gated, `last=supervisor-spawned`, and the owner is not killed

### Requirement: Owner open timeline

Only when the environment variable `KURU_OPEN_TIMELINE` is exactly `1` in the memory service owner process, the owner SHALL record named open milestones as nanosecond offsets from one monotonic anchor per process, in a bounded in-memory log sealed at endpoint publication.

#### Scenario: Record startup timing
- **WHEN** the owner advances through the phases of opening a store
- **THEN** It SHALL write that log once, after it has released its owner lock in close, as a non-durable owner-private file named for its service generation beside its endpoint, created through the checked private-file handle so that it never follows a link, truncates or replaces an existing file.
- **AND** A gated owner started with a starter token SHALL also stream each stamp, starting with the stamps already logged, to a non-durable owner-private file named from that token's activity tag beside its endpoint, created through the same checked create-only handle and written one unsynced line per stamp; when that name is already taken it SHALL leave streaming off, and it SHALL NOT append to or remove a stream file it did not create.
- **AND** It SHALL remove its own stream file while it holds its owner lock, after endpoint publication and before it serves, or on a failed open, and never in close.
- **AND** The close-time file SHALL carry only event names, offsets, one wall-clock anchor, the service generation, the binary version and counts; each stream line SHALL carry only an event name, its offset and its wall-clock time; neither SHALL carry a path, scope, SQL text, store identity, connection secret, credential or content.
- **AND** Recording, streaming or writing MUST NOT fail, cancel or reorder the open or serve, MUST NOT change the close's result or the order of its steps, and MUST NOT lengthen any successor's owner-lock wait.
- **AND** A gated open adds at most one unsynced write of at most 62 bytes per stamp plus one checked removal before it serves, with no wait or retry; that removal keeps the platform's checked-removal contract, so on Unix it syncs the stream's directory once, as endpoint publication already does, and nothing else is synced; after the lock release a gated close adds exactly one create-only, unsynced write of at most 8 KiB before it returns; and a failed open leaves no timeline file it created, except a stream file whose removal a concurrent reader made uncertain on Windows, which is not retried.
- **AND** A starter whose own environment has the variable exactly `1` MAY read only the stream file named from the token it passed to its owner, once, at its readiness deadline, without waiting or retrying; it SHALL then place an owner timeline clause before its client phase split that names the streamed events in file order and the last event, or reports the file absent, empty, stale (its first stamp precedes the starter's spawn) or unreadable, and that never carries a path, token, scope or tag.
- **AND** With the variable unset nothing SHALL change, including the supervisor protocol, the client's open stages and markers, and the owner-private directory contents. No other product code SHALL read, enumerate or remove these files. The variable MUST be documented only in the developer documentation.
- **AND** A Windows starter SHALL forward the variable to its owner only when it is exactly `1`.

#### Scenario: Unset changes nothing
- **WHEN** an owner opens, serves and closes without `KURU_OPEN_TIMELINE`, and a starter without it reaches its readiness deadline
- **THEN** the owner creates no `open-timeline-*` or `open-stream-*` file, the client's observed stage sequence is unchanged, no supervisor frame or marker differs, and the readiness deadline error carries no owner timeline clause

#### Scenario: Gated owner writes after releasing its lock
- **WHEN** an owner with `KURU_OPEN_TIMELINE=1` opens an existing project, serves and closes
- **THEN** no `open-timeline-*` file exists while the owner lock is held at any close step, and after the lock is released exactly one file named for the service generation exists with the canonical events in non-decreasing order, one wall-clock anchor, the binary version and the usage row count, and none of the data directory, project path, scope, scope hash, connection secret or store instance

#### Scenario: Write failure leaves the close unchanged
- **WHEN** the timeline file cannot be created because its name is occupied or its directory is unusable
- **THEN** the close still succeeds, the endpoint stays retired, the owner lock is free, and the occupying entry is untouched

#### Scenario: Successor owner during predecessor's write
- **WHEN** a successor owner starts after the predecessor released its owner lock but before the predecessor's timeline write finishes
- **THEN** the successor's open and its own generation-named file are unaffected, because each file's name is distinct and the write is exclusive-create

#### Scenario: Deadline names the held event
- **WHEN** a gated starter's gated owner is held after streaming `create-start` until the starter's readiness deadline passes
- **THEN** the deadline error keeps its leading text and carries `owner timeline:` with the owner's events in file order, `owner-main`, `owner-lock`, `startup-lock` and `create-start` among them, `last=create-start` and no later event, before a `client phases:` split that still parses

#### Scenario: Ungated starter reads nothing
- **WHEN** a starter without the variable reaches its readiness deadline while its owner's stream file exists
- **THEN** it reads no stream file and its error carries no owner timeline clause

#### Scenario: Stream absent after publication
- **WHEN** a gated owner started with a starter token publishes its endpoint and serves
- **THEN** its stream file was removed before it began serving, while it still held its owner lock, and no `open-stream-*` file remains

#### Scenario: Foreign tag never read
- **WHEN** a gated starter reaches its deadline while another token's stream file is present beside the endpoint
- **THEN** its clause is built only from the file named from its own token, or reports that file absent

#### Scenario: Taken stream name
- **WHEN** a gated owner's stream name is already taken by a file it did not create
- **THEN** the owner opens with streaming off and its in-memory log unchanged, the occupying file's bytes are unchanged and it is not removed, and a gated starter whose spawn followed that file's first stamp reports `owner timeline: stale`

### Requirement: Readiness wait bounded by owner progress

Under the maintainer's 2026-10-02 ruling, the elected starter MUST await its own owner's authenticated readiness while that owner's tagged activity advances. From spawn, `startup_timeout_secs` SHALL limit silence, including during individual engine starts. Its value, range and parse stay unchanged. The starter MUST NOT cap total time, retry the start, kill, replace or signal the owner.

#### Scenario: Only own progress renews readiness
- **WHEN** the starter polls during an open
- **THEN** it uses its own monotonic time at the first observation of changed stages, progress count or failing mark. A missing, foreign, unreadable or unchanged record never renews the wait.

#### Scenario: Distinct readiness failures
- **WHEN** the starter returns one of the four readiness failures below
- **THEN** it reports a typed error with a distinct leading text that is no prefix of another, uses the record's stage names and excludes paths, tags and tokens from progress details. Silence reports the advances and time since the last change followed by the client phase split.

#### Scenario: A progressing engine takes several windows
- **WHEN** an owned Dolt start passes its previous total interval while securing the lease, verifying the data directory and completing bootstrap work
- **THEN** completed steps advance only this open's count and allow startup to finish. A poll, timer, foreign listener or repeated attempt cannot renew the wait.

#### Scenario: Advancing owner is waited for
- **WHEN** the owner's record changes at least once in every `startup_timeout_secs` window and the owner becomes ready several windows after spawn
- **THEN** the starter attaches to that owner without error

#### Scenario: Stalled owner is abandoned naming its stage
- **WHEN** the owner's record last changed while naming a stage and then stays unchanged for `startup_timeout_secs`
- **THEN** the starter fails with `memory service readiness deadline exceeded`, naming that stage and a time since progress of one window, and the owner is not killed

#### Scenario: Exited owner fails at once
- **WHEN** the owner exits before readiness after the starter read its record naming a stage
- **THEN** the starter fails at the poll that observes the exit with `memory service exited before readiness`, the exit status and that stage, without waiting for the window

#### Scenario: Retired record fails at once
- **WHEN** a record the starter has read is retired before the starter attaches while the owner process remains alive
- **THEN** the starter fails at the poll that finds the record gone with `memory service ended its open before readiness`, naming the last stage seen, without waiting for the window

#### Scenario: Failing owner fails at once with its reason
- **WHEN** the owner marks its open failing with a reason before closing its engine, and its record carries that mark
- **THEN** the starter fails at the poll that reads that record with `memory service open failed before readiness`, naming the reason and the last stage seen, without waiting for the engine reap or the window

#### Scenario: Silent owner is abandoned one window after spawn
- **WHEN** the owner stays alive and never publishes a record
- **THEN** the starter fails with `memory service readiness deadline exceeded` one `startup_timeout_secs` after spawn, naming no stage

### Requirement: Activity record settled before the endpoint retires

An owner that published a tagged open activity record SHALL, in its close, await its publisher's last write after it stops accepting and before it retires its endpoint.

#### Scenario: Finish reporting startup activity
- **WHEN** the owner completes an open attempt or retires its endpoint
- **THEN** Once its endpoint is retired, the record SHALL change only by its failing mark or its retirement.
- **AND** That wait SHALL add no retry, sleep or new bound: the publisher writes until the record holds the latest activity, which no longer changes once the open has ended and its counter is quiet, and it never rewrites after a failed write once the open has ended, and the owner's retirement already awaited the same publisher.
- **AND** A failed or unwritten last write SHALL NOT fail the close or change its order. The failing mark of an owner that ends before its starter attached SHALL still be written from the publisher's last activity after that wait.

#### Scenario: Last write pending when the close begins
- **WHEN** the publisher's last write after its open has not completed when the owner stops accepting
- **THEN** the owner retires its endpoint only after that write completes or fails, and a read of the record after the endpoint retires returns the open's last activity until the record is retired.

#### Scenario: Unserved owner after the wait
- **WHEN** an owner whose loop failed before its starter attached has awaited its publisher before retiring its endpoint
- **THEN** it still marks the record failing with that failure's reason before its store closes, and retires the record after the close.

### Requirement: Private starter recovery input
An elected starter SHALL send any requested recovery key only on its existing private lifetime pipe. Receipt, truncation and departure SHALL be distinct. Ordinary starters MUST send no extra bytes. A failed start MAY carry a typed memory key refusal only for the corresponding starter. This diagnostic grants no authority and SHALL contain no credential, starter token or user text.

#### Scenario: A short input
- **WHEN** a recovery starter closes its pipe before the complete fixed-width input arrives
- **THEN** the owner cannot initialize or open memory from partial input

#### Scenario: Departure after recovery
- **WHEN** a recovery starter departs after delivering the input
- **THEN** the same owner lifecycle rules apply and existing clients keep their attachments

#### Scenario: Refusal correlation
- **WHEN** a starter observes an owner failure
- **THEN** a matching refusal retains its typed guidance, while a missing, damaged or differently tagged record grants no access and cannot misstate another owner's key result
