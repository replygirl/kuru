# Spec Delta

## MODIFIED Requirements

### Requirement: Bounded four-state outcome reconciliation

For the exact mutation ID, original view and request fingerprint the service SHALL report in flight, committed with a verified typed result, definitively absent or still uncertain. It MUST return a definite result when proved. It MUST NOT infer absence until all registered handlers returned or a failed owner and Dolt child were verified reaped and the branch recovered. Waiting SHALL follow the original work and expire on silence.

#### Scenario: Owner crashes after commit before reply
- **WHEN** the owner commits a request, crashes before its reply reaches the client, and a successor opens the project
- **THEN** the successor waits for old owner/Dolt cleanup and reports the matching committed outcome from retained evidence without redispatching the request.

#### Scenario: Work remains in flight
- **WHEN** an accepted worker has neither published its result nor settled before the outcome query's settlement wait ends
- **THEN** the query reports in-flight, the affected logical client stays fenced, and noncommit is not inferred from a missing row.

#### Scenario: Committed result is visible before the worker settles
- **WHEN** an outcome query for a main-view unit write or usage ledger record finds the exact durable receipt while its accepted worker is still registered
- **THEN** it reports committed without waiting for the worker, and the client's next mutation is ordered after that worker by the owner.

#### Scenario: Query arrives before the result is published
- **WHEN** an outcome query arrives while the accepted worker is registered and no durable evidence exists yet, or the query concerns a candidate view, candidate creation or candidate transition
- **THEN** the owner answers after the worker settles, reporting a definite outcome from evidence read after settlement, without holding the write guard during the wait. Other attachments may read and write throughout.

#### Scenario: Querying client leaves during the wait
- **WHEN** the client that sent an outcome query disconnects or cancels while the owner waits for settlement
- **THEN** the owner ends that wait promptly without replying and holds no frame budget, attachment slot or retirement count for it afterwards.

#### Scenario: Aborted handler cannot prove absence
- **WHEN** a registered request's handler is dropped before it returned
- **THEN** a same-generation outcome query that finds no receipt reports still uncertain, whatever other requests with the same ID do.

#### Scenario: Candidate receipt view was reclaimed
- **WHEN** an explicitly resolved candidate ref was reclaimed and its private receipt no longer appears on a reachable branch
- **THEN** a missing indexed row alone reports still uncertain rather than falsely asserting that its earlier accepted candidate write never committed.

#### Scenario: Cancelled write and sibling handle
- **WHEN** a client cancels a mutating RPC after dispatch but before a complete authenticated reply
- **THEN** its attachment is invalidated, sibling store/candidate/ledger handles cannot mutate, and a later authenticated outcome query uses the original logical ID rather than replaying the write.

#### Scenario: Worker progresses across several intervals
- **WHEN** an accepted writer repeatedly completes SQL steps while its outcome query waits for settlement
- **THEN** only fresh steps from the registered work on that key renew the wait. The owner may send a coalesced count for the querying attachment, but progress never proves an outcome. Elapsed time, other keys and registration alone cannot renew the wait.

#### Scenario: Evidence read stalls
- **WHEN** a lock-free probe stalls or finds no positive evidence
- **THEN** it proves no result. The owner can still await settlement and inspect guarded evidence. A stalled guarded lookup leaves uncertainty. A silent worker still running when the wait expires yields in flight.

#### Scenario: Session end evidence
- **WHEN** the uncertain-write fence checks Dolt's process list
- **THEN** settlement retains the existing assumption that Dolt removes a session only after its running command returns. Kuru does not independently verify that assumption.

#### Scenario: Complete rejection or incomplete reply
- **WHEN** the client receives a complete authenticated rejection
- **THEN** it may keep using the attachment.
- **WHEN** any mutating reply is incomplete
- **THEN** every logical session handle remains fenced against mutation until the exact outcome is reconciled. Reconnecting cannot remove the fence or authorize automatic replay.
