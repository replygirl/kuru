# Spec Delta

## MODIFIED Requirements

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
