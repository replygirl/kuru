# project-memory-service Specification

## Purpose

Define the per-project private memory service that owns writable Dolt lifetime, validates compatible local attachments, retains checked authority through accepted work and engine reap, and exposes exact candidate recovery while granting conversation-driving authority only through validated session claims.

## Requirements

### Requirement: One on-demand project storage owner

For a canonical project, Kuru SHALL start or attach to at most one private memory service which owns the writable store and Dolt supervisor independently of any conversation process.

#### Scenario: Open the project from another process
- **WHEN** a caller requests access to the project's live storage
- **THEN** Separate clients SHALL be able to attach to that service, and ending or crashing one client SHALL NOT close another client's storage attachment. The service SHALL retain its owned process and lifecycle authority through child reap.
- **AND** Ordinary drivers MAY concurrently drive distinct sessions only through validated session claims; one session SHALL have at most one live driver. A storage or inspection attachment alone SHALL NOT grant driving authority.

#### Scenario: Simultaneous cold starts
- **WHEN** two ordinary processes start from a cold project at the same time
- **THEN** exactly one service and one Dolt engine own that project, both processes attach to the same validated service generation and drive distinct fresh sessions, and no duplicate initialization or import occurs.

#### Scenario: Starter exits
- **WHEN** the process that started the service exits while another client remains attached
- **THEN** only the exiting client's claim and attachments end, the remaining client can read and write through its checked claim, and the engine stays owned.

### Requirement: Authenticated compatible local attachment

The service SHALL expose only private local IPC and SHALL require a bounded, versioned handshake before admitting a client.

#### Scenario: Establish a local service connection
- **WHEN** a client attempts to attach to an existing memory owner
- **THEN** It MUST verify canonical project identity, store instance, live service generation, compatible protocol and schema, and owner-private endpoint authority. Writable clients MUST carry one authenticated client identity consistently across their driver-presence and ordinary exchange attachments.
- **AND** The compatible protocol floor MUST prevent older writable clients from bypassing driver checks and MUST return actionable incompatibility refusal. The service MUST reject mismatches without disclosing storage credentials or killing/replacing an active service.
- **AND** Endpoint metadata, PIDs, ports or a caller-chosen session string alone SHALL NOT authorize attachment, driving or takeover.

#### Scenario: Wrong project or generation
- **WHEN** a client supplies another project's identity, a stale generation or an invalid runtime connection secret
- **THEN** attachment fails before a storage operation and leaves the active owner unchanged.

#### Scenario: Active older service
- **WHEN** an updated client encounters an active service with incompatible required protocol or schema
- **THEN** it receives an actionable incompatibility result and does not terminate or replace the service.

#### Scenario: Older writable caller
- **WHEN** a client omits the driver-compatible identity or protocol while a newer owner is live
- **THEN** the owner refuses it before any private session mutation instead of granting unclaimed write authority.

### Requirement: Idle shutdown and safe recovery

After startup handoff, starter departure or starter silence, the service SHALL begin shutdown as soon as the last attachment has released and every accepted operation has settled, with no idle window. Shutdown SHALL stop accepting and retire its endpoint, close pools, await its owned supervisor and Dolt reap, and release leases in that order.

#### Scenario: Awaiting the starter
- **WHEN** another client attaches and detaches before the client that started the service
- **THEN** the service remains available until authenticated handoff, starter pipe closure or the startup silence bound. Losing the starter never revokes another attachment or unsettled work.

#### Scenario: Explicit maintenance
- **WHEN** explicit maintenance retains the starter election gate
- **THEN** it may ask an owner with no other attachment to retire.

#### Scenario: Sequential completed commands
- **WHEN** a client arrives as the previous command finishes
- **THEN** it may attach to the still-live generation or wait for complete owned shutdown and start or attach to a successor within its startup budget. Meeting a retiring owner alone MUST NOT produce an error.

#### Scenario: Active client crosses idle interval
- **WHEN** a checked client remains attached beyond the legacy configured idle duration
- **THEN** the owner stays available and no idle deadline terminates its accepted work.

#### Scenario: Accepted work outlives its client
- **WHEN** the last client leaves with an accepted request pending
- **THEN** the owner and engine stay available through settlement and start shutdown immediately afterwards.

#### Scenario: Recovery after a crash
- **WHEN** a successor recovers after a crash
- **THEN** it SHALL use the existing lifecycle locks and uncertain-operation reconciliation before further mutation and SHALL never infer authority to kill a process from a stale PID or occupied port.

#### Scenario: Abandoned client
- **WHEN** a client crashes without explicit detach while another remains attached
- **THEN** the service reclaims only that client's attachment and remains usable for the other client.

#### Scenario: Candidate survives a lost attachment
- **WHEN** an attachment holding a candidate disconnects after an accepted candidate write but before explicit promotion or abandonment
- **THEN** the service releases the connection-owned handle without abandoning or deleting the candidate ref, leaving its branch and rows for exact-ref inspection and later explicit resolution.

#### Scenario: Dream publication follows the exact candidate outcome
- **WHEN** a dream candidate write or promotion loses its reply, including after the owner is replaced or a sibling advances live memory
- **THEN** the runtime retains the candidate and staged report, recovers the exact unit receipt and checked candidate handle before further candidate work, and publishes staged topology only from the exact promoted revision; an open or conflicted ref remains available for explicit resolution without automatic abandonment or replay.

### Requirement: Reachable exact-ref candidate resolution

The managed owner SHALL expose a bounded read-only inventory and status for validated exact Kuru candidate refs through the existing project memory command boundary, including after the initiating client exits.

#### Scenario: Resolve an inspected candidate
- **WHEN** a person requests an action on a retained candidate branch
- **THEN** Status MUST distinguish a proven open ref with unchanged live base, a proven open ref whose live base moved, an unsettled or otherwise uncertain transition, and a resolved or missing ref without inferring that an earlier accepted write never committed.
- **AND** CLI and TUI command discovery and dispatch MUST expose the same checked inspection and explicit abandonment route through their existing command systems.
- **AND** Explicit abandonment SHALL bind a new logical request identity to the selected exact ref, inspected base and head, exclude new attachments during its owner-authorized recheck and transition, settle accepted candidate writes and use typed transition proof before any checked ref transition.
- **AND** Changed, active, historical-stale, ambiguous or unverified refs MUST remain intact with an actionable refusal. Inspection MUST NOT dispatch a mutation. This route SHALL NOT automatically retry candidate creation or promotion, abandon on attachment loss, or offer a public stale-base merge or forced promotion.

#### Scenario: Candidate remains inspectable after the client exits
- **WHEN** an initiating dream client exits with a retained open or conflicted candidate
- **THEN** a later memory inspection lists its exact validated ref and checked status without changing its head, private rows or live revision

#### Scenario: Explicit selected abandonment
- **WHEN** a user selects a proven open candidate and confirms its exact inspected ref and head for abandonment
- **THEN** the owner settles any accepted work, rechecks the same ref and head, durably records only that candidate's explicit abandonment, and preserves unrelated candidates and live history

#### Scenario: Selected abandonment loses its reply
- **WHEN** the owner accepts exact selected abandonment but the client loses its reply, including across owner restart
- **THEN** the client retains its new request identity and exact ref/base/head, queries typed transition outcome without resending abandonment or fabricating a creation identity, and reports success only for proved Abandoned; unsettled or conflicting outcomes preserve the ref and mutation fence

#### Scenario: Selected abandonment is cancelled before dispatch
- **WHEN** the caller is cancelled after retaining the selected abandonment intent but before a transition request is sent
- **THEN** read-only inspection may restore explicit selection only for the checked still-open exact ref; missing or changed evidence stays uncertain, and no abandonment is replayed automatically

#### Scenario: Empty candidate outcome remains unproved after reclamation
- **WHEN** an empty candidate has the same target and base, its abandonment reply is lost, and its exact refs have been reclaimed
- **THEN** absence is reported separately from an extant conflict, but neither inspection nor closing and reopening proves the abandonment request succeeded; its pending caller remains fenced until typed proof is available

#### Scenario: Unknown same-generation request cannot claim reclaimed abandonment
- **WHEN** a caller queries a reclaimed candidate using an unregistered or differently bound selected-abandon request ID while the original owner generation is still live
- **THEN** the absence remains uncertain; only a completed handler for the exact ID and branch/base/head tuple or verified prior-owner reap can settle that inference

#### Scenario: Uncertain or changed candidate is preserved
- **WHEN** an earlier transition remains uncertain, a ref or head changes after inspection, or an active candidate view prevents safe resolution
- **THEN** explicit abandonment refuses without replaying promotion or deleting any candidate ref, and reports the unresolved state for later exact inspection

#### Scenario: Reconnect races idle shutdown
- **WHEN** a client attaches as the last attachment releases
- **THEN** it either attaches to the still-live generation or, within its startup budget, starts or attaches to a successor after complete owned shutdown, with no simultaneous owners and no error caused only by the retiring owner

#### Scenario: Service or engine crash
- **WHEN** the service or its Dolt engine exits during an uncertain operation
- **THEN** the next owner waits for retained cleanup, reconciles the durable receipt, and does not duplicate a committed effect

#### Scenario: Maintenance after the final client exits
- **WHEN** an authorized purge starts while the previous owner is shutting down or after it has retired
- **THEN** it waits for the owner lock, retains the starter and owner gates through its directory work, and no replacement can race it

#### Scenario: Maintenance while a client remains active
- **WHEN** an authorized purge encounters a service with another live attachment
- **THEN** it refuses within a bounded deadline without retiring the owner or writing purge intent, and that client remains usable

### Requirement: Typed conditional state service operations

The private storage service SHALL expose scalar versioned, value-only batch and coherent versioned batch reads and
conditional state publication through the existing generation-bound facade.

#### Scenario: Submit a conditional state change
- **WHEN** a client asks the service to update state against a prior observation
- **THEN** Conditional writes MUST be classified explicitly as logical receipt-bearing
  mutations. A stale response SHALL retain bounded key/expected/actual metadata as
  a definite refusal distinct from uncertain transport or storage failure.
- **AND** The
  protocol minor and exact pin SHALL change together; no session driver admission
  or arbitrary SQL authority SHALL follow from these operations.

#### Scenario: Stale managed write
- **WHEN** an attached client publishes with a stale expectation
- **THEN** it receives the typed stale refusal and may issue a fresh mutation
  without an unresolved accepted-write fence

#### Scenario: Uncertain managed write
- **WHEN** a reply is lost after a conditional request was accepted
- **THEN** the facade fences subsequent writes until the exact logical unit
  outcome is reconciled, including after checked successor attachment

### Requirement: Attachment-owned immutable state cut handles

The private service SHALL bind each state cut to its attachment, owner generation
and captured live/candidate identity.

#### Scenario: Read an immutable state snapshot
- **WHEN** an attached client captures or uses a state cut
- **THEN** Its read and close operations MUST use that
  exact handle and attachment, carry no mutation receipt and reject foreign,
  closed or restarted handles and crossed cursors. Disconnect SHALL release owned
  cuts, and retained cuts SHALL prevent idle retirement. Protocol minor and exact
  golden pin MUST advance together.
- **AND** Conditional publication SHALL keep its existing
  typed stale refusal and exact receipt/recovery classification while validating
  the full encoded request against the unchanged service envelope.

#### Scenario: Foreign or stale cut
- **WHEN** another attachment presents a handle, a cursor crosses cuts, or the owner restarts
- **THEN** the request refuses without silently reopening a new revision or granting candidate access

#### Scenario: Explicit close or disconnect
- **WHEN** the owning attachment closes a cut or disconnects
- **THEN** its retained cut resources release and later handle reads refuse while unrelated attachments remain usable

#### Scenario: Exact conditional request envelope
- **WHEN** an escaped conditional payload crosses the complete service request limit
- **THEN** local and remote preflight refuse before mutation or receipt, while the last fitting payload retains ordinary atomic publication

### Requirement: Exact context summary confirmation omits private bodies

The existing memory boundary SHALL provide a validated read-only exact context-summary identity confirmation on the caller's selected live or candidate view.

#### Scenario: Verify the result of a summary write
- **WHEN** the service checks a context summary against its expected identity
- **THEN** It SHALL inspect retained accepted summary records independently of the current cursor-selected window and return only bounded identity/provenance metadata or absence. It MUST NOT return summary text or reasoning/source bodies, activate a writable open for inspection, change revisions/receipts/cursors, or transfer candidate mutation authority.
- **AND** Existing uncertain-write fences and candidate recovery/inspection ownership SHALL remain authoritative before this confirmation is used for a runtime notice.

#### Scenario: Superseded accepted summary remains confirmable
- **WHEN** an exact accepted summary identity is requested after its cursor advanced to a later summary
- **THEN** the selected view confirms the original identity/provenance without exposing its summary body or mutating storage.

#### Scenario: Candidate isolation and invalid identity
- **WHEN** a candidate-only summary is queried from live main, or malformed identity/provenance is supplied
- **THEN** main does not observe the unpromoted candidate record and invalid input is refused before effects, with unchanged revision and no leaked private body.

### Requirement: Owner-internal exact candidate reconciliation

The managed owner SHALL offer typed candidate reconciliation only through an authenticated held candidate capability, binding a new request identity to the exact branch, expected candidate head and caller-captured live head.

#### Scenario: Reconcile a candidate operation
- **WHEN** a memory owner needs evidence from a specific candidate
- **THEN** It SHALL settle earlier uncertain work and serialize the short operation under existing owner mutation ownership. It MUST require a clean open current-schema candidate and exact current live equality to the supplied head before effects; live movement SHALL return a definite no-effect result.
- **AND** An accepted operation SHALL return unchanged, committed reconciliation or explicit conflict. Every accepted mutating path MUST retain exact request-bound outcome evidence; a lost reply MUST be queried without resending reconciliation.
- **AND** Same-generation unknown or differently bound request identities MUST remain unproved, and restart recovery MUST first prove original owner reap. Recovery SHALL validate the exact committed candidate head, parents and effective live base, issue a fresh checked handle for an open ref and preserve ambiguity.
- **AND** A proven noncommit MUST NOT fabricate the lost original conflict/no-op result. Existing candidate creation, promotion, abandonment and selected-ref outcomes MUST retain their exact identities. This is an internal step of checked dream publication, not a public stale-base merge command or forced promotion.

#### Scenario: Checked capability reconciles unrelated progress
- **WHEN** an authenticated candidate holder reconciles an exact clean head while ordinary live rows advanced
- **THEN** only that candidate receives the checked merge, main stays unchanged, and the response identifies the exact target and effective promotion base

#### Scenario: Foreign or changed request is refused
- **WHEN** a caller supplies a foreign handle, stale generation, changed head, non-open ref or historical schema
- **THEN** reconciliation refuses before mutation without adopting another candidate or changing live memory

#### Scenario: Exact outcome survives transport loss
- **WHEN** an accepted reconciliation reply is lost in the same generation or after owner restart
- **THEN** the original request is inspected without replay, only exact evidence clears uncertainty, and missing or unproved evidence cannot be reported as a committed merge

#### Scenario: Existing selected resolution uses updated inspection
- **WHEN** a reconciled candidate remains open for explicit resolution
- **THEN** its inspected effective base/head and fresh authenticated handle agree, and only a new exact selected abandonment request may dispose of it

### Requirement: Connection-bound session driver claims

The memory owner SHALL retain volatile session claims under its existing mutation guard, with exact client, session, claim and owner-generation identity.

#### Scenario: Drive a session through an attachment
- **WHEN** a client requests or uses a session driver claim
- **THEN** A dedicated retained presence connection SHALL own each claim independently of ordinary SQL exchange, candidate, dream and read-cut connections. Actual presence EOF MUST release only that connection's exact claim, and the existing final-attachment/accepted-work drain MUST trigger immediate service retirement without an idle timer.
- **AND** Native checked session leases MUST retain local driver exclusion across owner restart until admitted locally owned work has drained; no PID, elapsed time or lockfile deletion may reclaim them.

#### Scenario: Query replacement preserves presence
- **WHEN** an ordinary SQL exchange is cancelled or its primary stream is replaced while driver presence remains live
- **THEN** the session claim remains on its dedicated connection, the same driver continues only after its existing mutation fence is resolved, and replacement grants no new driving authority.

#### Scenario: Driver exits while a peer remains
- **WHEN** a driver closes normally or its process dies while another session remains attached
- **THEN** its actual connection loss releases only its own claim, the other session remains usable, and final-client exit later retires the endpoint and reaps Dolt before lifecycle authority is released.

#### Scenario: Owner restarts while a driver drains
- **WHEN** the memory owner exits while the original conversation process still owns admitted local work
- **THEN** ownership loss cancels later dispatch and stale private writes, the original process retains its native session barrier through checked local cleanup, and a same-session competing process cannot acquire that barrier before the drain completes.

#### Scenario: Maintenance meets a surviving driver
- **WHEN** purge or restore is requested after the memory owner exits but an original driver still retains native ownership through cleanup
- **THEN** maintenance refuses through the existing checked native/lifecycle exclusion, and a stale client's recovery cannot initialize a removed store before rejecting its old store instance.

#### Scenario: Two harnesses share an input store
- **WHEN** two Harness constructors receive clones of one local or remote memory view
- **THEN** each gets a distinct driver binding after resolving the input fence, may select a different session, and cannot share or bypass one global selected claim.

### Requirement: Exact volatile driver transition outcomes

Initial claim and session switch SHALL bind the exact authenticated client, expected old claim, target catalog expectation and request identity.

#### Scenario: Confirm a driver transition
- **WHEN** a client needs the result of an in-memory driver change
- **THEN** The owner MUST check these inputs and target availability under the same write guard before replacing the old claim; refusal MUST leave it unchanged. Cancellation or lost reply MUST retain the full tuple and fence driver work/local publication until existing handler-completion evidence and exact selected claim establish the outcome.
- **AND** Unknown, mismatched, evicted, disconnected or successor-generation state MUST remain uncertain rather than infer a prior accepted or refused switch. Checked reattachment MAY transfer only a proven still-owned claim after the original handler completes, atomically changing its connection ownership so late old-connection teardown cannot remove it.
- **AND** Volatile transition state MUST NOT become a durable registration schema or a generic receipt framework.

#### Scenario: Refused target preserves old claim
- **WHEN** a switch selects a driven, removed or changed target or supplies a stale old claim
- **THEN** the typed no-effect refusal preserves the old claim and no target becomes selected locally.

#### Scenario: Accepted switch reply is lost
- **WHEN** the owner switches to the exact target but its reply is lost or the caller is cancelled
- **THEN** the facade retains the request tuple and required native barriers, fences further driver work, and recovers or reattaches only the exact completed selected claim without replaying a guessed switch.

#### Scenario: Late teardown after checked reattachment
- **WHEN** an abandoned presence connection ends after a checked exact claim was transferred to a fresh channel
- **THEN** the old guard cannot remove the fresh connection's claim and unrelated claims remain unchanged.

### Requirement: Honest bounded live presence

An attached compatible memory view SHALL expose a bounded complete live-claim projection containing only safe session/claim/generation observation metadata. A standalone view without live-owner evidence MUST distinguish unknown presence from a known empty set. Listing MUST NOT expose private history, provider data, credentials, PID authority or another session's permission context.

#### Scenario: Attached and cold inspection
- **WHEN** an attached inspector lists concurrent sessions and a standalone cold inspector lists their retained catalog later
- **THEN** the attached result reports known live presence, the standalone result reports unknown presence, and neither makes a provider request or grants driving authority.

### Requirement: Compatible Linux self-launch after replacement

After its installed pathname is replaced, a running Linux Kuru SHALL launch its own compatible native memory service and lifetime supervisor from its actual running executable. It MUST NOT trim a deleted pathname or silently execute the new occupant. Explicit prepared supervisor selection and checked attachment compatibility MUST remain intact.

#### Scenario: Old mapped executable starts storage after update
- **WHEN** a retained running Kuru has its installed executable atomically replaced and subsequently needs a new project memory owner
- **THEN** its checked self-launch starts its own build's service and supervisor, or refuses unproved self-image authority, and never substitutes the replacement's protocol or engine

#### Scenario: Compatible active owner remains attached
- **WHEN** the project already has a checked compatible owner
- **THEN** replacement does not terminate that owner or change the existing attachment, driver claims, private state or uncertain-operation recovery

### Requirement: Owner-served native backup

The authenticated service SHALL check canonical project, store, generation and bounds before one typed backup on a dedicated attachment. It MUST stay alive through accepted work and keep ordinary claimed writers admitted. The client SHALL wait on verified progress for its own request. Client loss MUST withdraw unpublished destination authority without releasing accepted cleanup. Protocol version, classification and wire pin MUST advance together for contract changes.

#### Scenario: Concurrent attached writers

- **WHEN** a backup client captures while two ordinary clients drive distinct sessions
- **THEN** their authenticated writes continue through the same owner, whose accepted backup keeps it alive until native capture/validation cleanup settles

#### Scenario: Backup attachment disappears

- **WHEN** the dedicated backup connection reaches EOF during accepted work
- **THEN** the owner settles or retains its exact native operation and stage without deleting history, retiring a peer or publishing from cancelled authority

#### Scenario: Scope of the dedicated exchange

- **WHEN** an admitted client requests a native backup
- **THEN** the service exposes no arbitrary SQL, transfers no candidate or driver capabilities, acquires no project maintenance permit and releases ordinary mutation exclusion before copying or validation

#### Scenario: A slow or disconnected client

- **WHEN** an authenticated progress frame cannot be delivered or the client departs before publication
- **THEN** the owner withholds publication and finishes or retains its exact cleanup. A reply lost after checked publication leaves an uncertain caller outcome without authorizing replay.

### Requirement: Same-generation client handoff

A client handing off work SHALL keep its attachment until a successor has joined the same live owner generation and confirmed its own session admission. Handoff MUST NOT elect, provision, grant a driver by itself, or retry on a replacement generation.

#### Scenario: Missing or replaced owner
- **WHEN** a handoff finds no published endpoint or a different service generation for the same project
- **THEN** admission fails without starting a service, opening a local store or writing project state.

#### Scenario: Existing owner
- **WHEN** the successor authenticates to the expected generation
- **THEN** it receives an independent writable attachment and must separately claim the unchanged session through normal driver checks.

### Requirement: Command recovery awaits the selected abandonment outcome

After losing a selected abandonment reply, the CLI MUST await a single checked outcome query under the owner's existing operation safeguards. It MUST return on that outcome without additional polling or a command-wide timer and report success only on exact proof of abandonment.

#### Scenario: Slow conclusive recovery
- **WHEN** a checked query eventually proves the pending abandonment after more than the former command interval
- **THEN** the command reports success without replaying any mutation.

#### Scenario: Owner cannot prove abandonment
- **WHEN** the retained identity is missing, recovery fails, the candidate remains open, a conflict is preserved or the owner reports uncertainty
- **THEN** the command returns the original failure with the recovery evidence and sends no further request to settle that failure.

### Requirement: Consistent session reads and advancing history operations

The private service SHALL admit bounded catalog and transcript reads on the owning immutable read handle and refuse foreign or expired handles. History operations MUST detect silence without a fixed total while verified predecessor reads advance. A progress report MUST NOT be accepted as a completed result, durable receipt or grant of authority.

#### Scenario: Progress beyond the usual operation silence interval
- **WHEN** a public history operation completes successive predecessor reads across that interval
- **THEN** the attached client receives the checked result, and losing the owner or ceasing progress cannot masquerade as a successful result

### Requirement: Clients declare their own protocol

A memory client MUST declare the protocol it implements independently of the discovered endpoint. Both peers MUST reject incompatible protocol generations before any service operation or driver claim. The first generation with this rule SHALL be distinct from all clients that echoed the endpoint version. All existing project, generation, schema and authentication checks remain required.

#### Scenario: A compatible major advertises a later minor

- **WHEN** the client opens a newer same-major endpoint
- **THEN** the hello carries the client's own minor so the owner can refuse it before dispatch

#### Scenario: Earlier echoing client

- **WHEN** a client built with the original echoing handshake discovers a new owner
- **THEN** the advertised major fails that client's existing compatibility check before it sends a hello

#### Scenario: Older owner stays live

- **WHEN** the current client discovers an owner of the previous major
- **THEN** it reports incompatibility without treating the endpoint as abandoned or attempting a takeover

### Requirement: Project composer submissions

The memory service SHALL store literal composer submissions under the
dispatching session's checked claim. A bounded read SHALL return only
submitted prompt text and source session identities from active sessions
of this project, selected session first, with a truncation signal.
Unsent text, model output, generated command expansions, scripted turns,
private part history and non-prompt commands MUST stay outside this record.

#### Scenario: Concurrent sessions and restart

- **WHEN** two live sessions submit prompts and the application restarts
- **THEN** each session's literal prompts remain recallable, including original custom command text. A different driver cannot append under another session's claim.

#### Scenario: History lifecycle

- **WHEN** the user removes a session or opens another project
- **THEN** fresh recall omits that session or the original project's submissions. Restoring a session makes its entries available again. Project purge removes the history.

#### Scenario: Limited window

- **WHEN** the read reaches a count or byte limit
- **THEN** the response contains only whole entries and signals that part of history is outside the window.

### Requirement: Checked linked worktree resolution

Project resolution SHALL keep the exact opened workspace separate from its
memory path. A link MUST prove both Git records and the common repository
through checked native paths before selecting another directory's memory
identity. Resolution MUST work without an installed Git. A stored workspace
origin MUST require fresh proof before use and SHALL convey no tool authority.

#### Scenario: Linked checkout
- **WHEN** the nearest Git file points to a repository worktree record whose common directory and return path agree
- **THEN** the memory path is the corresponding directory of the main checkout or bare repository, even if its suffix exists only in the linked checkout.

#### Scenario: Independent or unconfirmed checkout
- **WHEN** the directory belongs to a separate clone or submodule or a link is missing its proof
- **THEN** the opened directory retains its own identity and any unverified link yields an explicit reason before a caller can select storage.

#### Scenario: Relocation or replacement
- **WHEN** a saved workspace is located from the same project after a checkout move
- **THEN** only the original physical worktree record, checkout and opened directory with a newly confirmed link identify the workspace, and missing or substituted directories grant no fallback.

#### Scenario: Unsafe path
- **WHEN** a repository link traverses an untrusted symlink, reparse point, ambiguous component or path escape
- **THEN** the claimed memory path is unavailable, including through a substituted projected subdirectory.

### Requirement: Shared worktree storage authority

Confirmed linked workspaces for a single resolved project SHALL use the same owner, endpoint path, session lease namespace, maintenance barrier and backup identity. The owner and client MUST independently check the workspace against that exact memory scope. Each driver MUST retain and verify its own workspace before selection or recovery. No operation may grant tool or configuration authority to a different directory.

#### Scenario: Two linked worktrees
- **WHEN** two sessions open different worktrees and a third client reads the main checkout
- **THEN** they see a single memory service generation and the same durable notes, and the session claim and lease checks still exclude a second driver for an already driven session.

#### Scenario: Missing corresponding subdirectory
- **WHEN** a linked workspace maps to a directory absent from the main checkout
- **THEN** the service verifies the existing prefix and both Git records without creating the absent directory and binds its endpoint to the full projected path.

#### Scenario: Different or changed project
- **WHEN** the caller supplies another project's scope or the link changes before driver selection
- **THEN** the request fails without adopting an unrelated owner or releasing an existing session claim.

#### Scenario: Project backup from a linked session
- **WHEN** a linked workspace captures or restores a project image
- **THEN** its native provenance names the shared project and the same absent-target and explicit-remap checks apply as in the main checkout.

### Requirement: One launch and administration scope

The runtime, diagnostic project identity, project leases, maintenance, backup, import, restore and ordinary memory commands MUST use the checked shared scope. Commands acting on a particular project MUST identify its directory. An unverified Git link MUST visibly fall back to independent storage before any store write. Tools, instructions, grants and checkpoints MUST keep the actual workspace.

#### Scenario: Worktree maintenance
- **WHEN** a person starts a purge in a linked worktree
- **THEN** the command identifies the shared project, warns that the whole project is affected and requires explicit confirmation before removal.

#### Scenario: Unverified checkout
- **WHEN** a checkout claims a repository which does not identify it
- **THEN** a visible warning precedes storing any session and the repository's memory stays inaccessible.

### Requirement: Checked read of a candidate's final record

The owner SHALL support a bounded read of the latest named record at a checked open candidate's exact branch, base and head. It SHALL report the immutable parent of the final staged commit only when proved, allowing the existing bounded chain of private reconciliations. The operation MUST NOT create, reopen for writing or resolve a candidate.

#### Scenario: A retained candidate outlives its initiating process
- **WHEN** an attached inspector requests the exact selected record after the initiator stops
- **THEN** the owner returns the captured row and proved parent if available, leaving both the private and live views unchanged

#### Scenario: A selected coordinate changed
- **WHEN** the caller supplies a different head, base, view, scope or resolved branch
- **THEN** the owner refuses the request without substituting another record or creating a writable attachment

### Requirement: Reattach an exact validated dream

A writable main session SHALL be able to recover a checked handle for an open candidate from its retained creation UUID and exact reviewed coordinates. Recovery MUST validate the store-bound branch identity and selected base and head. It MUST NOT infer an ID, retry creation, grant authority to an inspector or clear an earlier mutation fence.

#### Scenario: Original client stopped
- **WHEN** a later writer holds the original creation evidence and an exact open selection
- **THEN** authenticated lookup returns the existing checked candidate, sharing the caller's transition and recovery boundary

#### Scenario: Selection or authority is insufficient
- **WHEN** an inspector, another store or a caller with a missing or stale identity tries to recover a candidate
- **THEN** no writable view is returned and no ref changes

### Requirement: Private ledger attribution and settlement proof

Local and attached ledgers SHALL agree on invocation effort, attempt times and results, and session attribution. A settlement replay MUST compare attempted send results and times alongside the invocation outcome. Historical records without timing remain valid. The service SHALL reject incompatible peers before handling the revised private wire and keep ordinary summary reads independent of actor-list generation.

#### Scenario: Retry after losing a reply
- **WHEN** an identical settlement is reconciled and then retried with different times
- **THEN** only the matching evidence resolves. The durable result and session totals remain unchanged.

#### Scenario: Attached actor reporting
- **WHEN** an attached client requests the breakdown after timed and historical calls
- **THEN** the checked service returns the same actor evidence as local storage without prompt, tool or credential material.

#### Scenario: Replay differs only in the observed rejection

- **WHEN** a second settlement supplies the recorded attempt times with a different result for an attempt
- **THEN** it cannot match the original settlement or its proof
- **AND** historical rows and receipts carrying only times retain their previous meaning and encoding

### Requirement: Per-operation version metadata

The private service SHALL scope attribution to the selected mutation and include it in the operation receipt fingerprint. Concurrent sessions and candidate views MUST NOT share a current writer. A replay with different metadata MUST fail before an unrelated attribution can be reported as accepted.

#### Scenario: Concurrent writers and lost replies

- **WHEN** two views publish with different mode versions or a client loses a reply
- **THEN** the accepted mutations retain their own exact metadata and matching receipt outcomes
- **AND** changing the attributed writer on a retry conflicts with the original receipt

#### Scenario: Evidence is separate from authority

- **WHEN** content or a label resembles a writer record
- **THEN** that content cannot alter attribution, bypass driver checks or create access to a candidate

### Requirement: Checked decision across two store owners

The owners SHALL require authenticated, exact candidate and store identities for joint publication. One durable decision MUST govern both main revisions. Before a decision to publish, neither scope may expose changes. From that decision through proof of both effects, current and newly opened clients, including offline readers and maintenance, MUST NOT observe or modify a partially published result. Ordinary work SHALL NOT wait indefinitely for joint admission.

#### Scenario: Interrupted between stores

- **WHEN** publication stops after one store transitions
- **THEN** neither owner admits a partial ordinary read or mutation
- **AND** checked recovery uses the recorded decision and exact transition evidence to complete only outstanding work before releasing access.

#### Scenario: The caller loses the final response

- **WHEN** both transitions succeed and a response is lost
- **THEN** existing proof resolves the request without a duplicate transition or another consolidation.

#### Scenario: An owner or reader changes during preparation

- **WHEN** a conflicting client holds an offline view or an owner is replaced before its candidate can be verified
- **THEN** publication cannot admit a changed selection or expose a half result.

#### Scenario: A decision cannot be proved

- **WHEN** candidate, identity or outcome evidence is inconsistent or unavailable
- **THEN** the service refuses unsafe access and preserves evidence for recovery.

### Requirement: Definite refusal during joint publication

An owner that refuses an ordinary request for joint admission MUST do so before starting it, and MUST report the refusal separately from a storage failure. A client SHALL NOT treat a refused write as uncertain.

#### Scenario: Another session writes during publication

- **WHEN** another session sends a write while a dream step or its decision holds admission
- **THEN** the write is reported as not started, and that session can write again once publication settles, without recovery.

#### Scenario: An idle owner is asked to retire

- **WHEN** a decision is still pending and no other client is attached
- **THEN** the owner retires, and the next checked open recovers the recorded decision.

### Requirement: Dream steps wait without blocking

A dream step SHALL wait for ordinary requests that are already running. A step that is only waiting MUST NOT delay or refuse any other request. An owner MUST refuse a step at once while a backup is running. The wait MUST end when the step's client disconnects or the dream is cancelled, and nothing of it may remain on the owner. While a coordinator is at work, an ordinary open of either store MUST attach without settling that coordinator's decision, and the owner alone decides what to refuse.

#### Scenario: Another session works while a step waits

- **WHEN** a dream step waits for a running request and another session reads or writes
- **THEN** that session's requests are admitted
- **AND** the step proceeds once no request is running.

#### Scenario: A backup is running

- **WHEN** a dream step is attempted during a backup
- **THEN** the step is refused at once, both stores stay unchanged and other sessions keep working
- **AND** cancelling the dream settles without waiting for the backup.

#### Scenario: The coordinator leaves

- **WHEN** the client of a waiting step disconnects or gives up
- **THEN** the owner ends the wait, and later requests and steps are unaffected.

#### Scenario: A session opens a store while a step waits

- **WHEN** another session opens the project's or the personal store while a dream step waits
- **THEN** the open succeeds, and its requests are admitted until that owner is prepared
- **AND** an open that finds a decision without a live coordinator still settles it first.

#### Scenario: The dream is cancelled

- **WHEN** a dream is cancelled while one of its steps waits for a running request
- **THEN** publication ends without waiting for that request, and both owners are settled as cancelled.
