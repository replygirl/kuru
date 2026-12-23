# Spec Delta

## MODIFIED Requirements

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
